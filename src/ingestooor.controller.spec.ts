import type { TestingModule } from "@nestjs/testing";
import { Test } from "@nestjs/testing";

import { IngestooorController } from "./ingestooor.controller";

describe("AppController", () => {
  let ingestooorController: IngestooorController;

  beforeEach(async () => {
    const app: TestingModule = await Test.createTestingModule({
      controllers: [IngestooorController],
      providers: [],
    }).compile();

    ingestooorController = app.get<IngestooorController>(IngestooorController);
  });

  describe("root", () => {
    it('nothing', () => {
    });
  });
});
