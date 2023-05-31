export abstract class BaseCache {
  abstract get<T>(key: string): Promise<T | null>;
  abstract set<T>(key: string, value: T, ttl?: number): Promise<void>;
  abstract getMany<T>(keys: string[]): Promise<(T | null)[]>;
  abstract setMany<T>(keyValues: { key: string; value: T }[], ttl?: number): Promise<void>;

  async getOrSet<T>(key: string, setter: () => Promise<T>, ttl?: number): Promise<T> {
    const value = await this.get<T>(key);
    if (value) {
      return value;
    }
    const newValue = await setter();
    this.set(key, newValue, ttl);
    return newValue;
  }
}
