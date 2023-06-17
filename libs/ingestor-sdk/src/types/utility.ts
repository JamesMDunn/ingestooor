export interface Utility {
    getMintDecimals(mint: string): Promise<number>;
}