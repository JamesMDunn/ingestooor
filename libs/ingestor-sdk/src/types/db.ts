type AsPGPrimitive<T> = T extends string
  ? "text"
  : T extends number
  ? "number" | "smallint" | "bigint"
  : T extends boolean
  ? "boolean"
  : T extends Array<infer U>
  ? `${AsPGPrimitive<U>}[]`
  : T extends Buffer
  ? "bytea"
  : T extends Date
  ? "date"
  : never;

type PGRequired<T> = T extends null | undefined ? false : true;

/**
 * Example:
 * ```ts
 * type User = {
 *    name: string;
 *    age?: number;
 * }
 * ```
 *
 * Would result in:
 * ```ts
 * type SchemaColumns<User> = [
 *    ["name", string, true],
 *    ["age", number, false] // The last boolean is whether or not the column is required
 * ];
 * ```
 */
export type SchemaColumns<T extends Record<string, unknown>> = {
  [K in keyof T]: [K, AsPGPrimitive<T[K]>, PGRequired<T[K]>];
}[keyof T][];

export interface Schema<T extends Record<string, unknown>> {
  tableName: string;
  columns: SchemaColumns<T>;
}
