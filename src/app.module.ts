import { AmqpConnection, RabbitMQModule } from "@golevelup/nestjs-rabbitmq";
import { BaseCache, Utility } from "@lib/ingestor-sdk";
import { ALL_PARSERS } from "@lib/parsers";
import { Module } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";
import * as web3 from "@solana/web3.js";

import { RedisOrMemoryCache } from "./caches";
import { DataWriter } from "./data_writer";
import { DatabaseService } from "./database_service";
import { IngestooorService } from "./ingestooor.service";
import { ParserManager } from "./parser_lookup";
import { RabbitFactory } from "./rabbit_factory";
import { RabbitMQInit } from "./rmq_init";
import { SlotStatisticsParser } from "./slot_stats_parser";
import { StatusController } from "./status.controller";
import { EngineUtility } from "./utility";

@Module({
  imports: [
    ConfigModule.forRoot(),
    RabbitMQModule.forRootAsync(RabbitMQModule, {
      useFactory: (config: ConfigService) => RabbitFactory.createRabbitModule(config),
      inject: [ConfigService],
      imports: [ConfigModule],
    }),
  ],
  controllers: [StatusController],
  providers: [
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
      useFactory: async (cache: BaseCache, utility: Utility) => {
        const pm = new ParserManager(cache, utility);
        //local dev could adjust this to load only a subset of parsers
        await pm.loadParsers(ALL_PARSERS.concat(SlotStatisticsParser));
        return pm;
      },
      inject: [BaseCache, Utility],
    },
    {
      provide: RabbitMQInit,
      useFactory: async (amqpConnection: AmqpConnection) => {
        const rmqInit = new RabbitMQInit(amqpConnection);
        await rmqInit.init();
        return rmqInit;
      },
      inject: [AmqpConnection],
    },
    {
      provide: Utility,
      useClass: EngineUtility,
    },
    IngestooorService,
    DatabaseService,
    DataWriter,
  ],
})
export class AppModule {}
