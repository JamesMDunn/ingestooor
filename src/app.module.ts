import { AmqpConnection, RabbitMQModule } from "@golevelup/nestjs-rabbitmq";
import { BaseCache } from "@lib/ingestor-sdk";
import { ALL_PARSERS } from "@lib/parsers";
import { Module } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";
import * as web3 from "@solana/web3.js";

import { RedisOrMemoryCache } from "./caches";
import { DataWriter } from "./data_writer";
import { DLQInit } from "./dlq_init";
import { IngestooorService } from "./ingestooor.service";
import { StatusController } from "./status.controller";
import { ParserManager } from "./parser_lookup";
import { RabbitFactory } from "./rabbit_factory";

@Module({
  imports: [
    ConfigModule.forRoot(),
    RabbitMQModule.forRootAsync(RabbitMQModule, {
      useFactory: (config: ConfigService) => RabbitFactory.createRabbitModule(config),
      inject: [ConfigService],
      imports: [ConfigModule],
    }),
  ],
  controllers: [
    StatusController,
  ],
  providers: [
    IngestooorService,
    {
      provide: BaseCache,
      useFactory: (config: ConfigService) => RedisOrMemoryCache.create(config),
      inject: [ConfigService],
    },
    {
      provide: web3.Connection,
      useFactory: (config: ConfigService) => {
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
export class AppModule {}
