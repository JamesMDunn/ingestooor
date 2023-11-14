import type { LogLevel } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";

import { AppModule } from "./app.module";

async function bootstrap() {
  console.log("Begin bootstrap");

  const logLevels = (process.env.LOG_LEVELS?.split(",") ?? ["error", "warn", "log", "debug", "verbose"]) as LogLevel[];
  console.log("Log levels: ", logLevels);

  const app = await NestFactory.create(AppModule, {
    logger: logLevels,
    bufferLogs: true,
  });
  void app.listen(process.env.PORT ?? 3004);
  console.log("End bootstrap");
}
void bootstrap();
