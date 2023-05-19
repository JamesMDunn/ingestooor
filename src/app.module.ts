import { Module } from "@nestjs/common";
import { ConfigModule } from "@nestjs/config";

import { AppController } from "./app.controller";
import { AppService } from "./app.service";
import { IngestooorService } from "./ingestooor.service";

@Module({
  imports: [ConfigModule.forRoot()],
  controllers: [],
  providers: [IngestooorService],
})
export class AppModule {}
