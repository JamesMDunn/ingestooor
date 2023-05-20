import { ICache } from "@lib/ingestor-sdk";
import { Injectable } from "@nestjs/common";

@Injectable()
export class MemoryCache implements ICache {
    private cache: Map<string, any> = new Map<string, any>();

    async get<T>(key: string): Promise<T | null> {
        return this.cache.get(key);
    }
    getMany<T>(keys: string[]): Promise<(T | null)[]>{
        return Promise.all(keys.map(key => this.cache.get(key))) as Promise<(T | null)[]>;
    }

    async set<T>(key: string, value: T): Promise<void> {
        this.cache.set(key, value);
    }
    setMany<T>(keyValues: { key: string; value: T; }[]): Promise<void> {
        keyValues.forEach(kv => this.cache.set(kv.key, kv.value));
        return Promise.resolve();
    }
}