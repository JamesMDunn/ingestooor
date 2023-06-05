import { AmqpConnection, RabbitMQModule } from "@golevelup/nestjs-rabbitmq";
import { BaseCache } from "@lib/ingestor-sdk";
import { ALL_PARSERS } from "@lib/parsers";
import { Module, OnApplicationBootstrap } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";
import * as web3 from "@solana/web3.js"

import { RedisOrMemoryCache } from "./caches";
import { IngestooorService } from "./ingestooor.service";
import { ParserManager } from "./parser_lookup";
import { RabbitFactory } from "./rabbit_factory";
import { DLQInit } from "./dlq_init";
import { DataWriter } from "./data_writer";

@Module({
  imports: [
    ConfigModule.forRoot(),
    RabbitMQModule.forRootAsync(RabbitMQModule, {
      useFactory: RabbitFactory.createRabbitModule,
      inject: [ConfigService],
      imports: [ConfigModule],
    }),
  ],
  controllers: [],
  providers: [
    IngestooorService,
    {
      provide: BaseCache,
      useFactory: async (config: ConfigService) => RedisOrMemoryCache.create(config),
      inject: [ConfigService],
    },
    {
      provide: web3.Connection,
      useFactory: async (config: ConfigService) => {
        const conString = config.get<string>("RPC_URL");
        if (!conString) {
          throw new Error("RPC_URL not found");
        }
        return new web3.Connection(conString);
      },
      inject: [ConfigService],
    },
    {
      provide: ParserManager,
      useFactory: async (cache: BaseCache) => {
        const pm = new ParserManager(cache);
        //local dev could adjust this to load only a subset of parsers
        await pm.loadParsers(ALL_PARSERS);
        return pm;
      },
      inject: [BaseCache],
    },
    {
      provide: DLQInit,
      useFactory: async (amqpConnection: AmqpConnection) => {
        const dlqInit = new DLQInit(amqpConnection);
        await dlqInit.init();
        return dlqInit;
      },
      inject: [AmqpConnection],
    },
    DataWriter,
  ],
})
export class AppModule { }
