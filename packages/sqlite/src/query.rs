//! Runs a single statement.

use rusqlite::{CachedStatement, Connection};
use serde::Serialize;
use thinpane_native::Error;

use crate::value::{Cell, Parameters};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// It can be larger than what JavaScript tells apart, which then rounds it.
    last_insert_row_id: f64,
    changes: u64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Rows {
    /// Empty if there are no rows.
    columns: Vec<String>,
    values: Vec<Vec<Cell>>,
}

pub fn run(
    connection: &Connection,
    source: &str,
    parameters: &Parameters,
) -> Result<Outcome, Error> {
    let mut statement = prepare(connection, source, parameters)?;
    let mut rows = statement.raw_query();
    while rows.next()?.is_some() {}
    Ok(Outcome {
        last_insert_row_id: connection.last_insert_rowid() as f64,
        changes: connection.changes(),
    })
}

pub fn rows(
    connection: &Connection,
    source: &str,
    parameters: &Parameters,
    only_first: bool,
) -> Result<Rows, Error> {
    let mut statement = prepare(connection, source, parameters)?;
    let mut rows = statement.raw_query();
    let mut found = Rows::default();
    while let Some(row) = rows.next()? {
        // Before the first row, a statement that was kept can still have the columns that a table
        // had before.
        if found.values.is_empty() {
            let names = row.as_ref().column_names();
            found.columns = names.into_iter().map(str::to_owned).collect();
        }
        let values = (0..found.columns.len()).map(|index| Ok(row.get_ref(index)?.into()));
        found.values.push(values.collect::<Result<_, Error>>()?);
        if only_first {
            break;
        }
    }
    Ok(found)
}

/// The connection keeps the last ones, for when they run again. What has no parameter is `NULL`.
fn prepare<'a>(
    connection: &'a Connection,
    source: &str,
    parameters: &Parameters,
) -> Result<CachedStatement<'a>, Error> {
    let mut statement = connection.prepare_cached(source)?;
    match parameters {
        Parameters::List(values) => {
            let count = statement.parameter_count();
            if values.len() > count {
                let given = values.len();
                return Err(format!("the query has {count} parameters, not {given}").into());
            }
            for (index, value) in values.iter().enumerate() {
                statement.raw_bind_parameter(index + 1, &value.0)?;
            }
        }
        Parameters::Named(values) => {
            for (name, value) in values {
                let index = statement
                    .parameter_index(name)?
                    .ok_or_else(|| format!("the query has no parameter `{name}`"))?;
                statement.raw_bind_parameter(index, &value.0)?;
            }
        }
    }
    Ok(statement)
}
