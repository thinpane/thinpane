import type {Rows} from './native';

/** What fills in the `?` and names of a query. `true` and `false` are saved as `1` and `0`. */
export type SQLiteBindValue = string | number | boolean | null | Uint8Array | ArrayBuffer;
/** A list for each `?`, or an object for names, like `{$id: 1}` for `$id`. */
export type SQLiteBindParams = SQLiteBindValue[] | Record<string, SQLiteBindValue>;
export type SQLiteVariadicBindParams = SQLiteBindValue[];

/** They're either all in the first one, or one after the other. */
export function toParams(
  params: [SQLiteBindParams] | SQLiteVariadicBindParams,
): SQLiteBindParams {
  const [first] = params;
  if (params.length > 1) {
    return params as SQLiteVariadicBindParams;
  }
  if (first == null) {
    return [];
  }
  const isValue =
    typeof first !== 'object' || first instanceof ArrayBuffer || ArrayBuffer.isView(first);
  return isValue ? [first] : first;
}

export function toObjects<T>({columns, values}: Rows): T[] {
  return values.map(row => {
    const object: Record<string, unknown> = {};
    columns.forEach((column, index) => {
      const value = row[index];
      object[column] = value instanceof ArrayBuffer ? new Uint8Array(value) : value;
    });
    return object as T;
  });
}
