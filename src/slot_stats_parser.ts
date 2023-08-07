import { BaseParser, Column, ISlotStatisticsMessage, ISlotStatisticsParser, SchemaRows, QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";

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
    type: "text[]";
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
    type: "text[]";
  },
  {
    name: "mints";
    required: true;
    type: "text[]";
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
    required: true;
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
    type: "text[]",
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
    type: "text[]",
  },
  {
    name: "mints",
    required: true,
    type: "text[]",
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
    required: true,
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

export class SlotStatisticsParser extends BaseParser implements ISlotStatisticsParser {

  constructor() {
    super("SlotStatistics", []);
  }

  async processSlotStatistics(slotStatistics: ISlotStatisticsMessage): Promise<SchemaRows<Column[]>[]> {
    this.logger.verbose(`SlotStatistics processSlotStatistics`);
    const allData: SchemaRows<Column[]>[] = [];

    const programs = Object.keys(slotStatistics.slotStatistics.programs);
    const programCounts = Object.values(slotStatistics?.slotStatistics?.programs);

    const data: SlotStatisticsRow[] = [];
    data.push([
      slotStatistics.slotStatistics.slot,
      slotStatistics.slotStatistics.txSuccessCount,
      slotStatistics.slotStatistics.txSuccessFees,
      slotStatistics.slotStatistics.txSuccessFeesPriority,
      slotStatistics.slotStatistics.txErrorCount,
      slotStatistics.slotStatistics.txErrorFees,
      slotStatistics.slotStatistics.txErrorFeesPriority,
      slotStatistics.slotStatistics.txVoteCount,
      slotStatistics.slotStatistics.txVoteFees,
      slotStatistics.slotStatistics.txVoteErrorCount,
      slotStatistics.slotStatistics.txVoteErrorFees,

      programs,
      programCounts.map((c) => c.successCount),
      programCounts.map((c) => c.errorCount),

      slotStatistics.slotStatistics.payers,

      Object.keys(slotStatistics.slotStatistics.newTokenAccountCount),
      Object.values(slotStatistics.slotStatistics.newTokenAccountCount),

      slotStatistics.slotStatistics.newMintsFungibleCount,
      slotStatistics.slotStatistics.newMintsNonFungibleCount,
      slotStatistics.slotStatistics.info.join("; "),
    ]);
    const ret = new SlotStatisticsSchemaRows(data);
    allData.push(ret as SchemaRows<Column[]>);
    return allData;
  }

  async startup() {
    this.logger.log(`SlotStatistics startup`);
  }
}