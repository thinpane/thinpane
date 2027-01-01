//! The databases that are open.

use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::Path,
    sync::{Arc, Mutex},
};

use rusqlite::{Connection, config::DbConfig};
use thinpane_native::Error;

use crate::{
    location::IN_MEMORY,
    query::{self, Outcome, Rows},
    value::Parameters,
};

/// JavaScript knows them by numbers. Those it doesn't close are closed when the app ends or
/// reloads.
#[derive(Clone, Default)]
pub struct Databases(Arc<Mutex<Open>>);

#[derive(Default)]
struct Open {
    last: u32,
    databases: BTreeMap<u32, Arc<Database>>,
}

struct Database {
    path: String,
    /// None once it's closed.
    connection: Mutex<Option<Connection>>,
}

impl Databases {
    /// Makes it if it isn't there, and its folder too.
    pub fn open(&self, path: String) -> Result<u32, Error> {
        if path != IN_MEMORY
            && let Some(folder) = Path::new(&path).parent()
        {
            fs::create_dir_all(folder)
                .map_err(|error| format!("can't create {}: {error}", folder.display()))?;
        }
        let connection = Connection::open(&path)?;
        // Apps turn them on with a `PRAGMA`, as SQLite's docs say. This build has them on.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, false)?;
        let mut open = self.0.lock().unwrap();
        open.last += 1;
        let id = open.last;
        let connection = Mutex::new(Some(connection));
        open.databases
            .insert(id, Arc::new(Database { path, connection }));
        Ok(id)
    }

    /// What still runs finishes first.
    pub fn close(&self, id: u32) -> Result<(), Error> {
        let database = self.find(id)?;
        let connection = database.connection.lock().unwrap().take();
        self.0.lock().unwrap().databases.remove(&id);
        if let Some(connection) = connection {
            connection.close().map_err(|(_, error)| error)?;
        }
        Ok(())
    }

    /// With the files that SQLite puts next to it.
    pub fn delete(&self, path: String) -> Result<(), Error> {
        if path == IN_MEMORY {
            return Ok(());
        }
        // Nobody opens it meanwhile.
        let open = self.0.lock().unwrap();
        if open.databases.values().any(|other| other.path == path) {
            return Err(format!("can't delete {path} while it's open").into());
        }
        fs::remove_file(&path).map_err(|error| format!("can't delete {path}: {error}"))?;
        for ending in ["-journal", "-wal", "-shm"] {
            let file = format!("{path}{ending}");
            match fs::remove_file(&file) {
                Err(error) if error.kind() != ErrorKind::NotFound => {
                    return Err(format!("can't delete {file}: {error}").into());
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn exec(&self, id: u32, source: String) -> Result<(), Error> {
        self.with(id, |connection| Ok(connection.execute_batch(&source)?))
    }

    pub fn run(&self, id: u32, source: String, parameters: Parameters) -> Result<Outcome, Error> {
        self.with(id, |connection| {
            query::run(connection, &source, &parameters)
        })
    }

    pub fn rows(
        &self,
        id: u32,
        source: String,
        parameters: Parameters,
        only_first: bool,
    ) -> Result<Rows, Error> {
        self.with(id, |connection| {
            query::rows(connection, &source, &parameters, only_first)
        })
    }

    pub fn is_in_transaction(&self, id: u32) -> Result<bool, Error> {
        self.with(id, |connection| Ok(!connection.is_autocommit()))
    }

    fn with<T>(
        &self,
        id: u32,
        run: impl FnOnce(&Connection) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let database = self.find(id)?;
        let connection = database.connection.lock().unwrap();
        run(connection.as_ref().ok_or(CLOSED)?)
    }

    fn find(&self, id: u32) -> Result<Arc<Database>, Error> {
        let open = self.0.lock().unwrap();
        Ok(open.databases.get(&id).cloned().ok_or(CLOSED)?)
    }
}

const CLOSED: &str = "the database is closed";

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use serde_json::{Value, json};
    use tempfile::{TempDir, tempdir};

    use super::*;

    struct Test {
        databases: Databases,
        folder: TempDir,
    }

    impl Test {
        fn new() -> Self {
            Self {
                databases: Databases::default(),
                folder: tempdir().unwrap(),
            }
        }

        fn path(&self) -> String {
            let path = self.folder.path().join("inner/a.db");
            path.to_str().unwrap().to_owned()
        }

        fn open(&self) -> u32 {
            self.databases.open(self.path()).unwrap()
        }

        fn exec(&self, id: u32, source: &str) {
            self.databases.exec(id, source.to_owned()).unwrap();
        }

        fn run(&self, id: u32, source: &str, parameters: Value) -> Result<Value, String> {
            let parameters = serde_json::from_value(parameters).unwrap();
            let result = self.databases.run(id, source.to_owned(), parameters);
            result
                .map(|outcome| serde_json::to_value(outcome).unwrap())
                .map_err(|error| error.to_string())
        }

        fn rows(&self, id: u32, source: &str, parameters: Value) -> Value {
            let parameters = serde_json::from_value(parameters).unwrap();
            let rows = self
                .databases
                .rows(id, source.to_owned(), parameters, false);
            serde_json::to_value(rows.unwrap()).unwrap()
        }
    }

    #[test]
    fn keeps_rows() {
        let test = Test::new();
        let id = test.open();
        test.exec(
            id,
            "PRAGMA journal_mode = WAL; CREATE TABLE notes (id INTEGER PRIMARY KEY, text, size); ",
        );
        let insert = "INSERT INTO notes (text, size) VALUES (?, ?), ('b', NULL);";
        assert_eq!(
            test.run(id, insert, json!(["é👋", 1.5])),
            Ok(json!({"lastInsertRowId": 2.0, "changes": 2}))
        );
        test.databases.close(id).unwrap();

        let id = test.open();
        assert_eq!(
            test.rows(id, "SELECT * FROM notes", json!([])),
            json!({
                "columns": ["id", "text", "size"],
                "values": [[1.0, "é👋", 1.5], [2.0, "b", null]],
            })
        );
        let first = test.databases.rows(
            id,
            "SELECT id FROM notes".to_owned(),
            Parameters::List(Vec::new()),
            true,
        );
        assert_eq!(
            serde_json::to_value(first.unwrap()).unwrap()["values"],
            json!([[1.0]])
        );
        // It isn't in the middle of the query anymore.
        test.exec(id, "DROP TABLE notes");
    }

    #[test]
    fn keeps_types() {
        let test = Test::new();
        let id = test.open();
        // Whole numbers are negative, as JSON has another type for the others. JavaScript doesn't.
        let types = |parameters| {
            let source = "SELECT typeof($a) AS a, typeof($b) AS b";
            test.rows(id, source, parameters)["values"][0].clone()
        };
        assert_eq!(types(json!([-1, 1.5])), json!(["integer", "real"]));
        assert_eq!(types(json!(["1", true])), json!(["text", "integer"]));
        assert_eq!(types(json!({"$b": -1})), json!(["null", "integer"]));
        // Nothing stays from the last time.
        assert_eq!(types(json!([null])), json!(["null", "null"]));
        // Not even the columns.
        test.exec(id, "CREATE TABLE t (a); INSERT INTO t VALUES (1)");
        let columns = || test.rows(id, "SELECT * FROM t", json!([]))["columns"].clone();
        assert_eq!(columns(), json!(["a"]));
        test.exec(id, "ALTER TABLE t ADD COLUMN b");
        assert_eq!(columns(), json!(["a", "b"]));
    }

    #[test]
    fn says_what_is_wrong() {
        let test = Test::new();
        let id = test.open();
        let fails = |source: &str, parameters, reason: &str| {
            let error = test.run(id, source, parameters).unwrap_err();
            assert!(error.contains(reason), "{error}");
        };
        fails("SELEC", json!([]), "syntax error");
        fails("SELECT 1; SELECT 2", json!([]), "Multiple statements");
        fails("SELECT ?", json!([-1, -2]), "has 1 parameters, not 2");
        fails("SELECT $a", json!({"a": -1}), "no parameter `a`");
        test.databases.close(id).unwrap();
        fails("SELECT 1", json!([]), CLOSED);
        assert!(test.databases.close(id).is_err());
    }

    #[test]
    fn leaves_foreign_keys_off() {
        let test = Test::new();
        let id = test.open();
        let keys = || test.rows(id, "PRAGMA foreign_keys", json!([]))["values"].clone();
        assert_eq!(keys(), json!([[0.0]]));
        test.exec(id, "PRAGMA foreign_keys = ON");
        assert_eq!(keys(), json!([[1.0]]));
    }

    #[test]
    fn waits_for_others() {
        let test = Test::new();
        let [one, other] = [test.open(), test.open()];
        test.exec(one, "CREATE TABLE t (a); BEGIN IMMEDIATE");
        assert!(test.databases.is_in_transaction(one).unwrap());
        assert!(!test.databases.is_in_transaction(other).unwrap());
        thread::scope(|scope| {
            let insert = || test.run(other, "INSERT INTO t VALUES (1)", json!([]));
            let waiting = scope.spawn(insert);
            thread::sleep(Duration::from_millis(200));
            assert!(!waiting.is_finished());
            test.exec(one, "COMMIT");
            waiting.join().unwrap().unwrap();
        });
    }

    #[test]
    fn deletes_databases() {
        let test = Test::new();
        let delete = || test.databases.delete(test.path());
        assert!(delete().is_err());
        let id = test.open();
        test.exec(id, "PRAGMA journal_mode = WAL; CREATE TABLE t (a)");
        assert!(delete().is_err());
        test.databases.close(id).unwrap();
        // As after a crash.
        fs::write(format!("{}-wal", test.path()), "").unwrap();
        delete().unwrap();
        let folder = test.folder.path().join("inner");
        assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
    }
}
