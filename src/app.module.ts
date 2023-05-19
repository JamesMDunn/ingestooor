import { Module } from "@nestjs/common";
import { ConfigModule } from "@nestjs/config";

import { AppController } from "./app.controller";
import { AppService } from "./app.service";
import { IngestooorController } from "./ingestooor.controller";

@Module({
  imports: [ConfigModule.forRoot()],
  controllers: [IngestooorController],
  providers: [],
})
export class AppModule {}
