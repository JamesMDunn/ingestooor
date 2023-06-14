import { Controller, Get } from "@nestjs/common";

@Controller("status")
export class StatusController {
  @Get()
  healthcheck(): string {
    return `Lookin' good`;
  }
}
