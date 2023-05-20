import { NestFactory } from "@nestjs/core";
import { ConfigService } from '@nestjs/config';

import { AppModule } from "./app.module";
import { LogLevel } from "@nestjs/common";

async function bootstrap() {
  console.log("Begin bootstrap");

  const logLevels = (process.env.LOG_LEVELS?.split(",") ?? ["error", "warn", "log", "debug", "verbose"]) as LogLevel[];
  console.log("Log levels: ", logLevels);

  const app = await NestFactory.create(
    AppModule,
    {
      logger: logLevels,
      bufferLogs: true,
    }
  );
  app.listen(3000);
  console.log("End bootstrap");
}
void bootstrap();
