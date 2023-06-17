import { BaseCache } from "@lib/ingestor-sdk";
import type { ILogger } from "@lib/ingestor-sdk/types/log";
import { Injectable, Logger } from "@nestjs/common";
import type { ConfigService } from "@nestjs/config";
import * as CacheManager from "cache-manager";
import * as RedisCacheManager from "cache-manager-redis-yet";
import type { RedisClientType } from "redis";

//proxy to cache-manager w/ redis-store
//also see multicache note below, fancy enhancement when using redis
@Injectable()
export class RedisOrMemoryCache extends BaseCache {
  private static logger: ILogger = new Logger(RedisOrMemoryCache.name);

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private constructor(private cache: CacheManager.MultiCache | CacheManager.MemoryCache, private defaultTtl: number) {
    super();
  }

  del(key: string): Promise<void> {
    return this.cache.del(key);
  }

  get(key: string): Promise<string> {
    return this.cache.get(key) as Promise<string>;
  }

  set<T>(key: string, value: T, ttl?: number | undefined): Promise<void> {
    return this.cache.set(key, value, ttl ?? this.defaultTtl);
  }

  static async create(config: ConfigService): Promise<RedisOrMemoryCache> {
    const ttlString = config.get<string>("CACHE_DEFAULT_TTL_MS") ?? "3600000";
    const ttl = parseInt(ttlString);

    const memoryCache = await CacheManager.caching("memory", {
      max: 1000,
      ttl,
    });

    const url = config.get<string>("REDIS_URL");
    if (!url) {
      RedisOrMemoryCache.logger.warn("No REDIS_URL found, using memory cache");
      return new RedisOrMemoryCache(memoryCache, ttl);
    } else {
      RedisOrMemoryCache.logger.warn("REDIS_URL found, using redis cache");
      //use a cluster store
      const redisStore = await RedisCacheManager.redisStore({
        url,
      });
      //create redis cache
      const redisCache = await CacheManager.caching(redisStore);
      //multi-cache for faster reads on locally cached items but fallbacks to items
      //cached by other instances. writes always write both mem and redis.
      const cache = RedisOrMemoryCache.multicaching(memoryCache, redisCache);
      return new RedisOrMemoryCache(cache, ttl);
    }
  }

  //our own extension of multicache because I want "get"s from redis cache to do a "set" on the local cache.
  //for example, if an instance of this ingestor has cached a market (locally and in redis), other nodes
  //will NOT find it locally, WILL find it in redis, and should cache the value they got from redis to keep
  //using from memory cache. Big performance benefit here, with the downside that they have to lookup the
  //current TTL in redis on that initial "get".
  //atomicity is not considered important in this implementation.
  static multicaching(
    memoryCache: CacheManager.MemoryCache,
    redisCache: RedisCacheManager.RedisCache<RedisClientType>,
  ) {
    const cache = CacheManager.multiCaching([memoryCache, redisCache]);
    const redisStore = redisCache.store;
    //hack in a new "get"
    cache.get = async <T>(key: string) => {
      try {
        //try memory cache
        const val = await memoryCache.get<T>(key);
        if (val !== undefined) {
          return val;
        }
      } catch (e) {
        //stores handle recovery of errors, i'm copying what multicache code does here
        RedisOrMemoryCache.logger.error("Error getting from memory cache", e);
      }
      try {
        //try redis
        const redisVal = await redisCache.get<T>(key);
        if (redisVal !== undefined) {
          //get the ttl of that key in redis as we want to use the same in local cache
          const ttl = await redisStore.ttl(key);
          //now set it in memory cache
          await memoryCache.set(key, redisVal, ttl);
          //and return the value found in redis
          return redisVal;
        }
      } catch (e) {
        //stores handle recovery of errors, i'm copying what multicache code does here
        RedisOrMemoryCache.logger.error("Error getting from redis cache", e);
      }
    };

    return cache;
  }
}
