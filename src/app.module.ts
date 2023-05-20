import { Logger, Module } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";
import { RabbitMQModule } from "@golevelup/nestjs-rabbitmq";
import { ICache } from "@lib/ingestor-sdk";

import { createRabbitModule } from "./rabbit_factory";
import { IngestooorService } from "./ingestooor.service";
import { ParserManager } from "./parser_lookup";
import { MemoryCache } from "./caches";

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
    ParserManager,
    {
      provide: ICache,
      useClass: MemoryCache
    }
  ],
})
export class AppModule {}
