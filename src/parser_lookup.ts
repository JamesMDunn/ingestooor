import type {
  Account,
  IAccountParser,
  IInstructionParser,
  Instruction,
  IParser,
  ISlotStatisticsParser,
  ITransactionParser,
  Transaction,
} from "@lib/ingestor-sdk";
import { BaseCache, Utility } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";

@Injectable()
export class ParserManager {
  private logger: Logger = new Logger(ParserManager.name);
  private allParsers: IParser[] = [];
  private txParsers: ITransactionParser[] = [];
  private ssParsers: ISlotStatisticsParser[] = [];
  private ixParsers: IInstructionParser[] = [];
  private acctParsers: IAccountParser[] = [];
  private txProgramParserMap: Map<string, ITransactionParser[]> = new Map<string, ITransactionParser[]>();
  private ixProgramParserMap: Map<string, IInstructionParser[]> = new Map<string, IInstructionParser[]>();
  private acctProgramParserMap: Map<string, IAccountParser[]> = new Map<string, IAccountParser[]>();

  constructor(public cache: BaseCache, public utility: Utility) {}

  async loadParsers(parsers: { new (): IParser }[]) {
    //clear everything
    this.allParsers = [];
    this.txParsers = [];
    this.ssParsers = [];
    this.ixParsers = [];
    this.acctParsers = [];
    this.txProgramParserMap.clear();
    this.ixProgramParserMap.clear();
    this.acctProgramParserMap.clear();

    //get the parsers from our parser library
    //all parsers must have an empty constructor
    this.allParsers = parsers.map((a) => new a());

    this.logger.log(`found ${this.allParsers.length} parsers`);
    this.logger.log(`parsers: ${this.allParsers.map((a) => `${a.name}`).join(", ")}`);
    for (const parser of this.allParsers) {
      const parserLogger = new Logger(`${parser.name}`);
      this.logger.log(`initializing ${parser.name}`);
      await parser.init(this.cache, parserLogger, this.utility);
      this.logger.log(`initialized ${parser.name}`);
    }

    this.txParsers = this.allParsers.filter(
      (a) => (a as ITransactionParser).processTransaction !== undefined,
    ) as ITransactionParser[];
    this.logger.log(`found ${this.txParsers.length} tx parsers`);
    this.logger.log(`tx parsers: ${this.txParsers.map((a) => `${a.name}`).join(", ")}`);

    this.ssParsers = this.allParsers.filter(
      (a) => (a as ISlotStatisticsParser).processSlotStatistics !== undefined,
    ) as ISlotStatisticsParser[];
    this.logger.log(`found ${this.ssParsers.length} ss parsers`);
    this.logger.log(`ss parsers: ${this.ssParsers.map((a) => `${a.name}`).join(", ")}`);

    this.ixParsers = this.allParsers.filter(
      (a) => (a as IInstructionParser).processInstruction !== undefined,
    ) as IInstructionParser[];
    this.logger.log(`found ${this.ixParsers.length} ix parsers`);
    this.logger.log(`ix parsers: ${this.ixParsers.map((a) => `${a.name}`).join(", ")}`);

    this.acctParsers = this.allParsers.filter(
      (a) => (a as IAccountParser).processAccount !== undefined,
    ) as IAccountParser[];
    this.logger.log(`found ${this.acctParsers.length} acct parsers`);
    this.logger.log(`acct parsers: ${this.acctParsers.map((a) => `${a.name}`).join(", ")}`);

    //create maps of program id to parsers
    this.createProgramMap(this.txParsers, this.txProgramParserMap);
    this.logger.verbose(`txProgramParserMap: ${JSON.stringify(this.txProgramParserMap.entries())}`);
    this.createProgramMap(this.ixParsers, this.ixProgramParserMap);
    this.logger.verbose(`ixProgramParserMap: ${JSON.stringify(this.ixProgramParserMap.entries())}`);
    this.createProgramMap(this.acctParsers, this.acctProgramParserMap);
    this.logger.verbose(`acctProgramParserMap: ${JSON.stringify(this.acctProgramParserMap.entries())}`);
  }

  getSlotStatisticsParsers(): ISlotStatisticsParser[] {
    return this.ssParsers;
  }

  getByTransaction(tx: Transaction): ITransactionParser[] {
    this.logger.verbose("getByTransaction");

    const programIds = [
      ...new Set( //set for distinct
        tx.transaction.message.instructions
          .map((a) => a.programId?.toString())
          .concat(
            tx.meta?.innerInstructions?.flatMap((a) => a?.instructions?.map((b) => b?.programId?.toString())) ?? "",
          )
          .filter((a) => !!a && a !== ""),
      ),
    ];
    this.logger.verbose(`programIds: ${programIds.join(", ")}`);

    const parsersToUse = this.getParsersToUse(programIds, this.txProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.debug(
        `found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}: ${parsersToUse
          .map((a) => `${a.name}`)
          .join(", ")}`,
      );
    } else {
      this.logger.verbose(`found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}`);
    }

    this.logger.verbose("getByTransaction fin");
    return parsersToUse as ITransactionParser[];
  }

  getByInstruction(ix: Instruction): IInstructionParser[] {
    this.logger.verbose("getByInstruction");

    const parsersToUse = this.getParsersToUse([ix.program], this.ixProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.debug(
        `found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}: ${parsersToUse
          .map((a) => `${a.name}`)
          .join(", ")}`,
      );
    } else {
      this.logger.verbose(`found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}`);
    }

    this.logger.verbose("getByInstruction fin");
    return parsersToUse as IInstructionParser[];
  }

  getByAccount(acct: Account): IAccountParser[] {
    this.logger.verbose("getByAccount");

    const parsersToUse = this.getParsersToUse([acct.owner], this.acctProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.debug(
        `found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${
          acct.slot
        }: ${parsersToUse.map((a) => `${a.name}`).join(", ")}`,
      );
    } else {
      this.logger.verbose(
        `found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${acct.slot}`,
      );
    }

    this.logger.verbose("getByAccount fin");
    return parsersToUse as IAccountParser[];
  }

  //update map of program id to parsers
  //using the filter.  if filter becomes more complex
  //then this will need to be updated
  createProgramMap(parsers: IParser[], theMap: Map<string, IParser[]>) {
    const map = new Map<string, Set<IParser>>();
    for (const parser of parsers) {
      const pids = parser.filters.map((a) => a.program);
      for (const pid of pids) {
        if (map.has(pid)) {
          /* eslint-disable-next-line @typescript-eslint/no-non-null-assertion */
          map.get(pid)!.add(parser);
        } else {
          const s = new Set<IParser>();
          s.add(parser);
          map.set(pid, s);
        }
      }
    }

    for (const [key, value] of map.entries()) {
      const values = Array.from(value.values());
      theMap.set(key, values);
    }
  }

  //shared logic for finding parsers in the map
  getParsersToUse(programIds: string[], programParserMap: Map<string, IParser[]>): IParser[] {
    const parsersToUse = new Set<IParser>();
    for (const pid of programIds) {
      if (programParserMap.has(pid)) {
        /* eslint-disable-next-line @typescript-eslint/no-non-null-assertion */
        const parsers = programParserMap.get(pid)!;
        for (const parser of parsers) {
          parsersToUse.add(parser);
        }
      }
    }
    return Array.from(parsersToUse.values());
  }
}
