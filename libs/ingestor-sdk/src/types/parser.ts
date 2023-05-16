import type { AccountInfo, ParsedInstruction, ParsedTransaction, PublicKey } from "@solana/web3.js";

import type { Column, QueryRowFromColumns, Schema } from "./db";

export type Filter = {
  program: PublicKey;
};

export abstract class Parser<Col extends Column[]> {
  constructor(private name: string, private schema: Schema<Col>, public programIds: PublicKey[]) {}

  getFilters(): Filter[] {
    return this.programIds.map((programId) => ({ program: programId }));
  }
}

export abstract class ITransactionParser<Col extends Column[]> extends Parser<Col> {
  abstract processTransaction(transaction: ParsedTransaction): QueryRowFromColumns<Col>[];
}

export abstract class IInstructionParser<Col extends Column[]> extends Parser<Col> {
  abstract processInstruction(ix: ParsedInstruction): QueryRowFromColumns<Col>[];
}

export abstract class IAccountParser<Col extends Column[]> extends Parser<Col> {
  abstract processAccount<T>(account: AccountInfo<T>): QueryRowFromColumns<Col>[];
}

type JupColumns = [
  {
    name: "mintIn";
    required: true;
    type: "text";
  },
  {
    name: "mintOut";
    required: true;
    type: "text";
  },
  {
    name: "amountIn";
    required: true;
    type: "number";
  },
  {
    name: "amountOut";
    required: false;
    type: "number";
  },
];

const jupiterColumns: JupColumns = [
  {
    name: "mintIn",
    required: true,
    type: "text",
  },
  {
    name: "mintOut",
    required: true,
    type: "text",
  },
  {
    name: "amountIn",
    required: true,
    type: "number",
  },
  {
    name: "amountOut",
    required: false,
    type: "number",
  },
];

export class JupParser extends ITransactionParser<JupColumns> {
  constructor(name: string, public programIds: PublicKey[]) {
    super(
      name,
      {
        tableName: "jupiter",
        columns: jupiterColumns,
      },
      [],
    );
  }

  processTransaction(): QueryRowFromColumns<JupColumns>[] {
    return [
      ["", "", 0, 0],
      ["asdf", "asdf", 1, 1],
    ];
  }
}

type Test = QueryRowFromColumns<JupColumns>;
