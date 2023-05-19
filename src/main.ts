import { NestFactory } from "@nestjs/core";
import { ConfigService } from '@nestjs/config';

import { AppModule } from "./app.module";

async function bootstrap() {
  console.log("Begin bootstrap");
  const app = await NestFactory.create(AppModule);
  app.listen(3000);
  console.log("End bootstrap");
}
void bootstrap();
