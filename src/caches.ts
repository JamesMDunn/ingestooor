import { BaseCache } from "@lib/ingestor-sdk";
import type { ILogger } from "@lib/ingestor-sdk/types/log";
import { Injectable, Logger } from "@nestjs/common";
import type { ConfigService } from "@nestjs/config";
import * as CacheManager from "cache-manager";
import * as RedisStore from "cache-manager-redis-store";

//proxy to cache-manager w/ redis-store
@Injectable()
export class RedisOrMemoryCache extends BaseCache {
  private static logger: ILogger = new Logger(RedisOrMemoryCache.name);

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private constructor(private cache: CacheManager.Cache<any>) {
    super();
  }
  get(key: string): Promise<string> {
    return this.cache.get(key) as Promise<string>;
  }
  set<T>(key: string, value: T, ttl?: number | undefined): Promise<void> {
    return this.cache.set(key, value, ttl);
  }

  static async create(config: ConfigService): Promise<RedisOrMemoryCache> {
    const ttlString = config.get<string>("CACHE_DEFAULT_TTL") ?? "3600";
    const ttl = parseInt(ttlString);
    const url = config.get<string>("REDIS_URL");
    if (!url) {
      RedisOrMemoryCache.logger.warn("No REDIS_URL found, using memory cache");
      const cache = await CacheManager.caching("memory", { ttl });
      return new RedisOrMemoryCache(cache);
    } else {
      RedisOrMemoryCache.logger.warn("REDIS_URL found, using redis cache");
      const cache = await CacheManager.caching({
        store: RedisStore,
        url,
        ttl,
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
      } as any);
      return new RedisOrMemoryCache(cache);
    }
  }
}
