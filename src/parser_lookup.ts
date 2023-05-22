import type {
  Account,
  Column,
  IAccountParser,
  IInstructionParser,
  Instruction,
  IParser,
  ITransactionParser,
  Transaction,
} from "@lib/ingestor-sdk";
import { ICache } from "@lib/ingestor-sdk";
import { Inject, Injectable, Logger } from "@nestjs/common";

@Injectable()
export class ParserManager {
  private logger: Logger = new Logger(ParserManager.name);
  private allParsers: IParser[] = [];
  private txParsers: ITransactionParser<Column[]>[] = [];
  private ixParsers: IInstructionParser<Column[]>[] = [];
  private acctParsers: IAccountParser<Column[]>[] = [];
  private txProgramParserMap: Map<string, ITransactionParser<Column[]>[]> = new Map<
    string,
    ITransactionParser<Column[]>[]
  >();
  private ixProgramParserMap: Map<string, IInstructionParser<Column[]>[]> = new Map<
    string,
    IInstructionParser<Column[]>[]
  >();
  private acctProgramParserMap: Map<string, IAccountParser<Column[]>[]> = new Map<string, IAccountParser<Column[]>[]>();

  constructor(@Inject(ICache) public cache: ICache) {}

  async loadParsers(parsers: [new () => IParser]) {
    //clear everything
    this.allParsers = [];
    this.txParsers = [];
    this.ixParsers = [];
    this.acctParsers = [];
    this.txProgramParserMap.clear();
    this.ixProgramParserMap.clear();
    this.acctProgramParserMap.clear();

    //get the parsers from our parser library
    //all parsers must have an empty constructor
    this.allParsers = parsers.map((a) => new a());

    this.logger.log(`found ${this.allParsers.length} parsers`);
    this.logger.log(`parsers: ${this.allParsers.map((a) => `${a.group}:${a.name}`).join(", ")}`);
    for (const parser of this.allParsers) {
      const parserLogger = new Logger(`${parser.group}:${parser.name}`);
      this.logger.log(`initializing ${parser.group}:${parser.name}`);
      await parser.init(this.cache, parserLogger);
      this.logger.log(`initialized ${parser.group}:${parser.name}`);
    }

    this.txParsers = this.allParsers.filter(
      (a) => (a as ITransactionParser<Column[]>).processTransaction !== undefined,
    ) as ITransactionParser<Column[]>[];
    this.logger.log(`found ${this.txParsers.length} tx parsers`);
    this.logger.log(`tx parsers: ${this.txParsers.map((a) => `${a.group}:${a.name}`).join(", ")}`);

    this.ixParsers = this.allParsers.filter(
      (a) => (a as IInstructionParser<Column[]>).processInstruction !== undefined,
    ) as IInstructionParser<Column[]>[];
    this.logger.log(`found ${this.ixParsers.length} ix parsers`);
    this.logger.log(`ix parsers: ${this.ixParsers.map((a) => `${a.group}:${a.name}`).join(", ")}`);

    this.acctParsers = this.allParsers.filter(
      (a) => (a as IAccountParser<Column[]>).processAccount !== undefined,
    ) as IAccountParser<Column[]>[];
    this.logger.log(`found ${this.acctParsers.length} acct parsers`);
    this.logger.log(`acct parsers: ${this.acctParsers.map((a) => `${a.group}:${a.name}`).join(", ")}`);

    //create maps of program id to parsers
    this.createProgramMap(this.txParsers, this.txProgramParserMap);
    this.logger.verbose(`txProgramParserMap: ${JSON.stringify(this.txProgramParserMap.entries())}`);
    this.createProgramMap(this.ixParsers, this.ixProgramParserMap);
    this.logger.verbose(`ixProgramParserMap: ${JSON.stringify(this.ixProgramParserMap.entries())}`);
    this.createProgramMap(this.acctParsers, this.acctProgramParserMap);
    this.logger.verbose(`acctProgramParserMap: ${JSON.stringify(this.acctProgramParserMap.entries())}`);
  }

  getByTransaction(tx: Transaction): ITransactionParser<Column[]>[] {
    this.logger.verbose("getByTransaction");

    const programIds = tx.transaction.message.instructions.map((a) => a.programId.toString());
    this.logger.verbose(`programIds: ${programIds.join(", ")}`);

    const parsersToUse = this.getParsersToUse(programIds, this.txProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.log(
        `found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}: ${parsersToUse
          .map((a) => `${a.group}:${a.name}`)
          .join(", ")}`,
      );
    } else {
      this.logger.verbose(`found ${parsersToUse.length} parsers for tx ${tx.transaction.signatures[0]}`);
    }

    this.logger.verbose("getByTransaction fin");
    return parsersToUse as ITransactionParser<Column[]>[];
  }

  getByInstruction(ix: Instruction): IInstructionParser<Column[]>[] {
    this.logger.verbose("getByInstruction");

    const parsersToUse = this.getParsersToUse([ix.program], this.ixProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.log(
        `found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}: ${parsersToUse
          .map((a) => `${a.group}:${a.name}`)
          .join(", ")}`,
      );
    } else {
      this.logger.verbose(`found ${parsersToUse.length} parsers for ix ${ix.program} slot ${ix.slot}`);
    }

    this.logger.verbose("getByInstruction fin");
    return parsersToUse as IInstructionParser<Column[]>[];
  }

  getByAccount(acct: Account): IAccountParser<Column[]>[] {
    this.logger.verbose("getByAccount");

    const parsersToUse = this.getParsersToUse([acct.owner], this.acctProgramParserMap);

    if (parsersToUse.length > 0) {
      this.logger.log(
        `found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${
          acct.slot
        }: ${parsersToUse.map((a) => `${a.group}:${a.name}`).join(", ")}`,
      );
    } else {
      this.logger.verbose(
        `found ${parsersToUse.length} parsers for acct ${acct.key} owned by ${acct.owner} in slot ${acct.slot}`,
      );
    }

    this.logger.verbose("getByAccount fin");
    return parsersToUse as IAccountParser<Column[]>[];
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
