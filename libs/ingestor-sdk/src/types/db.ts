type UnwrapSchemaGeneric<T extends Record<string, unknown>> = {
  [K in keyof T]: [K, T[K]];
};

export type Schema<T extends Record<string, unknown>> = {
  table: string;
  columns: UnwrapSchemaGeneric<T>;
};
