export abstract class Utility {
  abstract getMintDecimals(mint: string): Promise<number>;
}
