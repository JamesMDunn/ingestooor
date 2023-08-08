import type {
  Column,
  ISlotStatisticsMessage,
  ISlotStatisticsParser,
  QueryRowFromColumns,
  Schema,
  SchemaRows,
} from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";

export class SlotStatisticsParser extends BaseParser implements ISlotStatisticsParser {
  constructor() {
    super("SlotStatistics", []);
  }

  processSlotStatistics(slotStatisticsMessage: ISlotStatisticsMessage): Promise<SchemaRows<Column[]>[]> {
    this.logger.verbose(`processSlotStatistics`);
    const allData: SchemaRows<Column[]>[] = [];

    const slotStatistics = slotStatisticsMessage.slotStatistics;

    const programs = slotStatistics.programs ? Object.keys(slotStatistics.programs) : [];
    const programCounts = slotStatistics.programs ? Object.values(slotStatistics.programs) : [];

    const newTokenMints = slotStatistics.newTokenAccounts ? Object.keys(slotStatistics.newTokenAccounts) : [];
    const newTokenCounts = slotStatistics.newTokenAccounts ? Object.values(slotStatistics.newTokenAccounts) : [];

    const data: SlotStatisticsRow[] = [];
    data.push([
      slotStatistics.slot,
      slotStatistics.txSuccess,
      slotStatistics.txSuccessFees,
      slotStatistics.txSuccessFeesPriority,
      slotStatistics.txErr,
      slotStatistics.txErrFees,
      slotStatistics.txErrFeesPriority,
      slotStatistics.txVote,
      slotStatistics.txVoteFees,
      slotStatistics.txVoteErr,
      slotStatistics.txVoteErrFees,

      programs,
      programCounts.map((c) => c.success),
      programCounts.map((c) => c.failed),

      slotStatistics.payers,

      newTokenMints,
      newTokenCounts,

      slotStatistics.mintsFungibleNew,
      slotStatistics.mintsNonfungibleNew,
      slotStatistics.info?.join("; "),
    ]);
    const ret = new SlotStatisticsSchemaRows(data);
    allData.push(ret as SchemaRows<Column[]>);
    return Promise.resolve(allData);
  }

  startup() {
    this.logger.log(`SlotStatistics startup`);
    return Promise.resolve();
  }
}

export type SlotStatisticsColumns = [
  {
    name: "slot";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_success_count";
    required: true;
    type: "integer";
  },
  {
    name: "tx_success_fees";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_success_fees_priority";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_error_count";
    required: true;
    type: "integer";
  },
  {
    name: "tx_error_fees";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_error_fees_priority";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_vote_count";
    required: true;
    type: "integer";
  },
  {
    name: "tx_vote_fees";
    required: true;
    type: "bigint";
  },
  {
    name: "tx_vote_error_count";
    required: true;
    type: "integer";
  },
  {
    name: "tx_vote_error_fees";
    required: true;
    type: "bigint";
  },
  {
    name: "programs";
    required: true;
    type: "pubkey[]";
  },
  {
    name: "program_success_counts";
    required: true;
    type: "integer[]";
  },
  {
    name: "program_error_counts";
    required: true;
    type: "integer[]";
  },
  {
    name: "payers";
    required: true;
    type: "pubkey[]";
  },
  {
    name: "mints";
    required: true;
    type: "pubkey[]";
  },
  {
    name: "mint_new_account_counts";
    required: true;
    type: "integer[]";
  },
  {
    name: "new_mints_fungible_count";
    required: true;
    type: "integer";
  },
  {
    name: "new_mints_nonfungible_count";
    required: true;
    type: "integer";
  },
  {
    name: "info";
    required: false;
    type: "text";
  },
];

const slotStatisticsColumns: SlotStatisticsColumns = [
  {
    name: "slot",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_success_count",
    required: true,
    type: "integer",
  },
  {
    name: "tx_success_fees",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_success_fees_priority",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_error_count",
    required: true,
    type: "integer",
  },
  {
    name: "tx_error_fees",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_error_fees_priority",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_vote_count",
    required: true,
    type: "integer",
  },
  {
    name: "tx_vote_fees",
    required: true,
    type: "bigint",
  },
  {
    name: "tx_vote_error_count",
    required: true,
    type: "integer",
  },
  {
    name: "tx_vote_error_fees",
    required: true,
    type: "bigint",
  },
  {
    name: "programs",
    required: true,
    type: "pubkey[]",
  },
  {
    name: "program_success_counts",
    required: true,
    type: "integer[]",
  },
  {
    name: "program_error_counts",
    required: true,
    type: "integer[]",
  },
  {
    name: "payers",
    required: true,
    type: "pubkey[]",
  },
  {
    name: "mints",
    required: true,
    type: "pubkey[]",
  },
  {
    name: "mint_new_account_counts",
    required: true,
    type: "integer[]",
  },
  {
    name: "new_mints_fungible_count",
    required: true,
    type: "integer",
  },
  {
    name: "new_mints_nonfungible_count",
    required: true,
    type: "integer",
  },
  {
    name: "info",
    required: false,
    type: "text",
  },
];

export type SlotStatisticsRow = QueryRowFromColumns<SlotStatisticsColumns>;

export class SlotStatisticsSchema implements Schema<SlotStatisticsColumns> {
  tableName = "time_slot_stats";
  columns = slotStatisticsColumns;
}

export class SlotStatisticsSchemaRows implements SchemaRows<SlotStatisticsColumns> {
  schema = new SlotStatisticsSchema();
  constructor(public rows: SlotStatisticsRow[]) {}
}
