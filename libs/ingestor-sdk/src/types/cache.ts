import { stringify } from "../utils";

export abstract class BaseCache {
  abstract del(key: string): Promise<void>;
  abstract get(key: string): Promise<string>;
  abstract set(key: string, value: string, ttlMs?: number): Promise<void>;

  getObject<T>(key: string): Promise<T | null> {
    return this.get(key).then((value) => {
      if (value) {
        return JSON.parse(value) as T;
      }
      return null;
    });
  }

  setObject<T>(key: string, value: T, ttlMs?: number): Promise<void> {
    return this.set(key, stringify(value), ttlMs);
  }

  async getOrSet(key: string, setter: () => Promise<string>, ttlMs?: number): Promise<string> {
    const value = await this.get(key);
    if (value) {
      return value;
    }
    const newValue = await setter();
    await this.set(key, newValue, ttlMs);
    return newValue;
  }

  async getOrSetObject<T>(key: string, setter: () => Promise<T>, ttlMs?: number): Promise<T> {
    const value = await this.getObject<T>(key);
    if (value) {
      return value;
    }
    const newValue = await setter();
    await this.setObject(key, newValue, ttlMs);
    return newValue;
  }
}
