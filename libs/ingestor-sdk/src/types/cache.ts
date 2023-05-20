
export interface ICache {
    get<T>(key: string): Promise<T | null>;
    set<T>(key: string, value: T): Promise<void>;
    getMany<T>(keys: string[]): Promise<(T | null)[]>;
    setMany<T>(keyValues: { key: string; value: T }[]): Promise<void>;
    //atomic setters in the future if needed
  }

  export const ICache = Symbol("ICache");