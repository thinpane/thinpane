import {
  createContext,
  useContext,
  useEffect,
  useEffectEvent,
  useState,
  type ReactNode,
} from 'react';

import {openDatabaseAsync} from './open';
import type {SQLiteDatabase, SQLiteOpenOptions} from './SQLiteDatabase';

export interface SQLiteProviderProps {
  databaseName: string;
  /** A path or a `file://` address. `defaultDatabaseDirectory` if it's left out. */
  directory?: string;
  options?: SQLiteOpenOptions;
  /** Called when it's open, before anything in the provider is shown. Good for making tables. */
  onInit?: (db: SQLiteDatabase) => Promise<void>;
  /**
   * Called if it can't be opened, or `onInit` fails. Nothing in the provider is shown then. If it's
   * left out, the error is thrown for an error boundary.
   */
  onError?: (error: Error) => void;
  children?: ReactNode;
}

const SQLiteContext = createContext<SQLiteDatabase | null>(null);

/**
 * Opens a database for the components in it, which get it with `useSQLiteContext`. They're shown
 * once it's open. It's closed when the provider goes away.
 */
export function SQLiteProvider(props: SQLiteProviderProps) {
  // Another database starts from nothing, so that no component uses the old one once it's closed.
  return <OpenDatabase key={JSON.stringify([props.directory, props.databaseName])} {...props} />;
}

function OpenDatabase({
  databaseName,
  directory,
  options,
  onInit,
  onError,
  children,
}: SQLiteProviderProps) {
  const [db, setDb] = useState<SQLiteDatabase | null>(null);
  const [error, setError] = useState<{thrown: unknown} | null>(null);

  // It stays open when these change, as functions are often new each time.
  const open = useEffectEvent(() => openDatabaseAsync(databaseName, options, directory));
  const init = useEffectEvent((opened: SQLiteDatabase) => onInit?.(opened));
  const fail = useEffectEvent((thrown: unknown) => {
    if (onError) {
      onError(thrown as Error);
    } else {
      setError({thrown});
    }
  });

  useEffect(() => {
    let isGone = false;
    const opening = (async () => {
      const opened = await open();
      try {
        if (!isGone) {
          await init(opened);
        }
      } catch (thrown) {
        await opened.closeAsync();
        throw thrown;
      }
      return opened;
    })();
    opening.then(
      opened => !isGone && setDb(opened),
      thrown => !isGone && fail(thrown),
    );
    return () => {
      isGone = true;
      setDb(null);
      opening.then(
        opened => opened.closeAsync(),
        () => {},
      );
    };
  }, []);

  if (error) {
    throw error.thrown;
  }
  return db && <SQLiteContext value={db}>{children}</SQLiteContext>;
}

/** The database of the `SQLiteProvider` around the component. */
export function useSQLiteContext(): SQLiteDatabase {
  const db = useContext(SQLiteContext);
  if (!db) {
    throw new Error('useSQLiteContext must be used within a <SQLiteProvider>');
  }
  return db;
}
