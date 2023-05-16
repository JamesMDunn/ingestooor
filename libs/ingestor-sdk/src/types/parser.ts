import type { AccountInfo, ParsedInstruction, ParsedTransaction, PublicKey } from "@solana/web3.js";

import type { Schema } from "./db";

export type Filter = {
  program: PublicKey;
};

export type ProcessedDataPoint<DataPoints extends Record<string, unknown>> = DataPoints[keyof DataPoints][];

// TODO: See if we can preserve order of types for an object
// export type ProcessedDataPoint<DataPoints extends Record<string, unknown>> = {
//   [K in keyof DataPoints]: DataPoints[K];
// }[keyof DataPoints][];

export abstract class Parser<DataPoints extends Record<string, unknown>> {
  constructor(private name: string, private schema: Schema<DataPoints>, public programIds: PublicKey[]) {}

  getFilters(): Filter[] {
    return this.programIds.map((programId) => ({ program: programId }));
  }
}

export abstract class ITransactionParser<DataPoints extends Record<string, unknown>> extends Parser<DataPoints> {
  constructor(name: string, schema: Schema<DataPoints>, programIds: PublicKey[]) {
    super(name, schema, programIds);
  }
  abstract processTransaction(transaction: ParsedTransaction): ProcessedDataPoint<DataPoints>[];
}

export abstract class IInstructionParser<DataPoints extends Record<string, unknown>> extends Parser<DataPoints> {
  constructor(name: string, schema: Schema<DataPoints>, programIds: PublicKey[]) {
    super(name, schema, programIds);
  }
  abstract processInstruction(ix: ParsedInstruction): ProcessedDataPoint<DataPoints>[];
}

export abstract class IAccountParser<DataPoints extends Record<string, unknown>> extends Parser<DataPoints> {
  constructor(name: string, schema: Schema<DataPoints>, programIds: PublicKey[]) {
    super(name, schema, programIds);
  }
  abstract processAccount<T>(account: AccountInfo<T>): ProcessedDataPoint<DataPoints>[];
}

type JupData = {
  mintIn: string;
  mintOut: string;
  amountIn: number;
  amountOut: number;
  someRandomArray?: string[];
};

export class JupParser extends ITransactionParser<JupData> {
  constructor(public programIds: PublicKey[]) {
    super(
      "JupiterParser",
      {
        tableName: "jupiter-swaps",
        columns: [
          ["mintIn", "text", true],
          ["mintOut", "text", true],
          ["amountIn", "number", true],
          ["amountOut", "number", true],
          ["someRandomArray", "text[]", false],
        ],
      },
      [],
    );
  }

  processTransaction(): ProcessedDataPoint<JupData>[] {
    return [
      ["", "", 0, 0, []],
      ["SOL", "SOL", 100, 100, ["hello", "world"]],
    ];
  }
}
