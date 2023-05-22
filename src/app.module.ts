import { RabbitMQModule } from "@golevelup/nestjs-rabbitmq";
import { ICache } from "@lib/ingestor-sdk";
import { ALL_PARSERS } from "@lib/parsers";
import { Module } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";

import { MemoryCache } from "./caches";
import { IngestooorService } from "./ingestooor.service";
import { ParserManager } from "./parser_lookup";
import { createRabbitModule } from "./rabbit_factory";

@Module({
  imports: [
    ConfigModule.forRoot(),
    RabbitMQModule.forRootAsync(RabbitMQModule, {
      imports: [ConfigModule],
      useFactory: createRabbitModule,
      inject: [ConfigService],
    }),
  ],
  controllers: [],
  providers: [
    IngestooorService,
    {
      provide: ParserManager,
      useFactory: async (cache: ICache) => {
        const pm = new ParserManager(cache);
        //local dev could adjust this to load only a subset of parsers
        await pm.loadParsers(ALL_PARSERS);
        return pm;
      },
      inject: [ICache],
    },
    {
      provide: ICache,
      useClass: MemoryCache,
    },
  ],
})
export class AppModule {}
