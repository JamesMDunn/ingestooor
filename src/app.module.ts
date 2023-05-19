import { Logger, Module } from "@nestjs/common";
import { ConfigModule, ConfigService } from "@nestjs/config";
import { RabbitMQModule } from "@golevelup/nestjs-rabbitmq";

import { createRabbitModule } from "./rabbit_factory";
import { IngestooorService } from "./ingestooor.service";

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
  ],
})
export class AppModule {}
