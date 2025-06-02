// code adapted from https://github.com/DeFi-Carrot/jup-carrot-integration/blob/main/amm/src/math.rs

// calculate the shares earned from depositing the usd
pub fn shares_earned(
    usd_value: u128,
    shares_supply: u64,
    shares_decimals: u8,
    vault_tvl: u128,
    round_up: bool,
) -> Option<u64> {
    if vault_tvl.le(&0) || shares_supply.le(&0) {
        // if vault_tvl or shares_supply is 0 or less, just mint 100 shares
        ui_to_amount(100.0, shares_decimals)
    } else {
        // Calculate shares
        let shares = if round_up {
            let prod = usd_value.checked_mul(shares_supply as u128)?;
            let sum = prod.checked_add(vault_tvl - 1)?;
            sum.checked_div(vault_tvl)?
        } else {
            let prod = usd_value.checked_mul(shares_supply as u128)?;
            prod.checked_div(vault_tvl)?
        };

        // Check if the result fits within u64
        if shares > (u64::MAX as u128) {
            Some(u64::MAX) // Handle overflow case, e.g., by returning the maximum u64 value
        } else {
            Some(shares as u64)
        }
    }
}

fn ui_to_amount(ui: f64, decimal: u8) -> Option<u64> {
    // Convert the floating-point to an integer without losing precision
    let multiplier = (10u64).checked_pow(decimal as u32)?;
    let ui_int = (ui * (multiplier as f64)).round() as u64;

    // Check for overflow during conversion
    ui_int.checked_mul(multiplier)
}
