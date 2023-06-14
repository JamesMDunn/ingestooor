export function zip<T, U>(a: T[], b: U[]): [T, U][] {
  return a.map((k, i) => [k, b[i] as U]);
}

export function stringify(obj: any): string {
  return JSON.stringify(
    obj,  
    (key, value) =>
      typeof value === 'bigint'
        ? value.toString()
        : value,
    2
  );
}