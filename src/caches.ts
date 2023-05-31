import { BaseCache } from "@lib/ingestor-sdk";
import { Injectable } from "@nestjs/common";

@Injectable()
export class MemoryCache extends BaseCache {
  /* eslint-disable-next-line @typescript-eslint/no-explicit-any */
  private cache: Map<string, any> = new Map<string, any>();

  get<T>(key: string): Promise<T | null> {
    const val = this.cache.get(key);
    return Promise.resolve(val);
  }
  getMany<T>(keys: string[]): Promise<(T | null)[]> {
    return Promise.all(keys.map((key) => this.cache.get(key))) as Promise<(T | null)[]>;
  }

  set<T>(key: string, value: T, ttl?: number): Promise<void> {
    if (ttl) {
      console.warn("ttl not implemented in memory cache");
    }
    this.cache.set(key, value);
    return Promise.resolve();
  }
  setMany<T>(keyValues: { key: string; value: T }[], ttl?: number): Promise<void> {
    if (ttl) {
      console.warn("ttl not implemented in memory cache");
    }
    keyValues.forEach((kv) => this.cache.set(kv.key, kv.value));
    return Promise.resolve();
  }
}
