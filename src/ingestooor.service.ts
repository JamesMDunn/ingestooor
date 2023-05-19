import { Payload, Ctx, RmqContext } from '@nestjs/microservices';

export class IngestooorService {

    
  receiveMessage(@Payload() data: any, @Ctx() context: RmqContext) {

  }
}