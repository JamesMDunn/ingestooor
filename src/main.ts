import { NestFactory } from "@nestjs/core";
import { Transport, MicroserviceOptions } from '@nestjs/microservices';
import { ConfigService } from '@nestjs/config';

import { AppModule } from "./app.module";

import { getParserImplementations } from "@lib/ingestor-sdk";

import { PhoenixFillParser } from "./parsers";

async function bootstrap() {
  console.log("Begin bootstrap");

  const app = await NestFactory.create(AppModule);
  const configService = app.get(ConfigService);
 
  const rabbitUrl = configService.get('RABBITMQ_URL');
  const rabbitQueue = configService.get('RABBITMQ_QUEUE');
  const debug = configService.get('DEBUG_USER');

  console.log(`Will use RabbitMQ at ${rabbitUrl?.replace(/:[!\/].*?@/, ':*****@')}`);

  let args = undefined;
  //for local testers, create them a queue that trims messages
  if (debug) {
    console.log(`DEBUG MODE: Using user ${debug} for queue suffix and setting debug args`);
    args = {
      'x-message-ttl': 36000000,
      'x-max-length': 1000,
    }
  }
 
  console.log("Connecting microservice");
  await app.connectMicroservice<MicroserviceOptions>({
    transport: Transport.RMQ,
    options: {
      urls: [rabbitUrl],
      queue: `${rabbitQueue}${debug ? `.${debug}` : ''}`,
      queueOptions: {
        durable: true,
        arguments: args,
      },
    },
  });
 
  console.log("Starting microservice");
  void app.startAllMicroservices();
}
void bootstrap();
