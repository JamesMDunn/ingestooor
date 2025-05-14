use borsh::{BorshDeserialize, BorshSerialize};
use bytemuck::{Pod, Zeroable};
use solana_sdk::pubkey::Pubkey;

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug)]
#[repr(C)]
pub struct WithdrawalRequest {
    pub batch_id: u64,
    pub request_id: u64,
    pub receipt_token_amount: u64,
    pub created_at: i64,
    pub supported_token_mint: Option<Pubkey>,
    pub supported_token_program: Option<Pubkey>,
    pub _reserved: [u8; 14],
}
#[repr(C)]
#[derive(BorshSerialize, Pod, BorshDeserialize, Clone, Copy, Zeroable, Debug)]
pub struct FundAccount {
    pub data_version: u16,
    pub bump: u8,
    pub reserve_account_bump: u8,
    pub treasury_account_bump: u8,
    pub wrap_account_bump: u8,
    pub _padding: [u8; 8],
    pub transfer_enabled: u8,
    pub address_lookup_table_enabled: u8,
    pub address_lookup_table_account: Pubkey,
    pub reserve_account: Pubkey,
    pub treasury_account: Pubkey,
    pub receipt_token_mint: Pubkey,
    pub receipt_token_program: Pubkey,
    pub receipt_token_decimals: u8,
    pub _padding2: [u8; 7],
    pub receipt_token_supply_amount: u64,
    pub one_receipt_token_as_sol: u64,
    pub receipt_token_value_updated_slot: u64,
    pub receipt_token_value: TokenValuePod,
    pub withdrawal_batch_threshold_interval_seconds: i64,
    pub withdrawal_fee_rate_bps: u16,
    pub withdrawal_enabled: u8,
    pub deposit_enabled: u8,
    pub donation_enabled: u8,
    pub _padding3: [u8; 3],
    pub sol: AssetState,
    pub _padding4: [u8; 15],
    pub num_supported_tokens: u8,
    pub supported_tokens: [SupportedToken; 30],
    pub normalized_token: NormalizedToken,
    pub _padding5: [u8; 15],
    pub num_restaking_vaults: u8,
    pub restaking_vaults: [RestakingVault; 16],
    pub _reserved: [u8; 112],
    pub operation: OperationState,
    pub wrap_account: Pubkey,
    pub wrapped_token: WrappedToken,
    pub num_token_swap_strategies: u8,
    pub _padding6: [u8; 7],
    pub token_swap_strategies: [TokenSwapStrategy; 30],
    pub _reserved1: [u8; 3616],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct AssetPod {
    pub discriminant: u8,
    pub _padding: [u8; 7],
    pub sol_amount: u64,
    pub token_amount: u64,
    pub token_mint: Pubkey,
    pub token_pricing_source: TokenPricingSourcePod,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct TokenPricingSourcePod {
    pub discriminant: u8,
    pub _padding: [u8; 7],
    pub address: Pubkey,
}
#[repr(C)]
#[derive(BorshDeserialize, BorshSerialize, Clone, Copy, Zeroable, Debug)]
pub struct TokenAllocatedAmount {
    pub total_amount: u64,
    pub num_records: u8,
    pub _padding: [u8; 7],
    pub records: [TokenAllocatedAmountRecord; 10],
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct TokenAllocatedAmountRecord {
    pub amount: u64,
    pub contribution_accrual_rate: u16,
    pub _padding: [u8; 6],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct TokenValuePod {
    pub numerator: [AssetPod; 33],
    pub num_numerator: u64,
    pub denominator: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct AssetState {
    pub token_mint: Pubkey,
    pub token_program: Pubkey,
    pub accumulated_deposit_capacity_amount: u64,
    pub accumulated_deposit_amount: u64,
    pub depositable: u8,
    pub _padding: [u8; 4],
    pub withdrawable: u8,
    pub normal_reserve_rate_bps: u16,
    pub normal_reserve_max_amount: u64,
    pub withdrawal_last_created_request_id: u64,
    pub withdrawal_last_processed_batch_id: u64,
    pub withdrawal_last_batch_enqueued_at: i64,
    pub withdrawal_last_batch_processed_at: i64,
    pub withdrawal_pending_batch: WithdrawalBatch,
    pub _padding2: [u8; 15],
    pub withdrawal_num_queued_batches: u8,
    pub withdrawal_queued_batches: [WithdrawalBatch; 10],
    pub _reserved: [u8; 56],
    pub withdrawable_value_as_receipt_token_amount: u64,
    pub withdrawal_user_reserved_amount: u64,
    pub operation_receivable_amount: u64,
    pub operation_reserved_amount:u64,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct WithdrawalBatch {
    pub batch_id: u64,
    pub num_requests: u64,
    pub receipt_token_amount: u64,
    pub enqueued_at: i64,
    pub _reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct SupportedToken {
    pub mint: Pubkey,
    pub program: Pubkey,
    pub decimals: u8,
    pub _padding: [u8; 7],
    pub pricing_source: TokenPricingSourcePod,
    pub one_token_as_sol: u64,
    pub token: AssetState,
    pub rebalancing_amount: u64,
    pub sol_allocation_weight: u64,
    pub sol_allocation_capacity_amount: u64,
    pub pending_unstaking_amount_as_sol: u64,
    pub one_token_as_receipt_token: u64,
    pub _reserved: [u8; 48],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct NormalizedToken {
    pub mint: Pubkey,
    pub program: Pubkey,
    pub decimals: u8,
    pub enabled: u8,
    pub _padding: [u8; 6],
    pub pricing_source: TokenPricingSourcePod,
    pub one_token_as_sol: u64,
    pub operation_reserved_amount: u64,
    pub _reserved: [u8; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct RestakingVault {
    pub vault: Pubkey,
    pub program: Pubkey,
    pub supported_token_mint: Pubkey,
    pub receipt_token_mint: Pubkey,
    pub receipt_token_program: Pubkey,
    pub receipt_token_decimals: u8,
    pub _padding: [u8; 7],
    pub one_receipt_token_as_sol: u64,
    pub receipt_token_pricing_source: TokenPricingSourcePod,
    pub receipt_token_operation_reserved_amount:u64,
    pub receipt_token_operation_receivable_amount: u64,
    pub sol_allocation_weight: u64,
    pub sol_allocation_capacity_amount: u64,
    pub _padding2: [u8; 7],
    pub num_delegations: u8,
    pub delegations: [RestakingVaultDelegation; 30],
    pub reward_commission_rate_bps:u16,
    pub _padding3: [u8; 5],
    pub num_compounding_reward_tokens: u8,
    pub compounding_reward_token_mints: [Pubkey; 10],
    pub _padding4: [u8; 7],
    pub num_distributing_reward_tokens: u8,
    pub distributing_reward_token_mints: [Pubkey; 30],
    pub _reserved: [u8; 2296],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct RestakingVaultDelegation {
    pub operator: Pubkey,
    pub supported_token_allocation_weight: u64,
    pub supported_token_allocation_capacity_amount: u64,
    pub supported_token_delegated_amount: u64,
    pub supported_token_undelegating_amount:u64,
    pub supported_token_redelegating_amount: u64,
    pub _reserved: [u8; 24],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct OperationState {
    pub updated_slot: u64,
    pub updated_at: i64,
    pub expired_at: i64,
    pub _padding: [u8; 5],
    pub no_transition: u8,
    pub next_sequence: u16,
    pub num_operated: u64, //todo: fix it
    pub next_command: OperationCommandEntryPod,
    pub _reserved: [u8; 49],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct OperationCommandEntryPod {
    pub num_required_accounts: u8,
    pub _padding: [u8;7],
    pub required_accounts: OperationCommandAccountMetaPod,
    pub command: OperationCommandPod,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct OperationCommandAccountMetaPod {
    pub pubkey: Pubkey,
    pub is_writable: u8,
    pub _padding: [u8;7],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, BorshDeserialize, BorshSerialize, Debug)]
pub struct OperationCommandPod {
    pub discriminant: u8,
    pub buffer: [u8; 3126],
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct WrappedToken {
    pub mint: Pubkey,
    pub program: Pubkey,
    pub decimals: u8,
    pub enabled: u8,
    pub num_holders: u8,
    pub _padding: [u8; 5],
    pub supply: u64,
    pub retained_amount: u64,
    pub holders: [WrappedTokenHolder; 30],
    pub _reserved: [u8; 776],
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct WrappedTokenHolder {
    pub token_account: Pubkey,
    pub amount: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct TokenSwapStrategy {
    pub from_token_mint: Pubkey,
    pub to_token_mint: Pubkey,
    pub swap_source: TokenSwapSourcePod,
    pub _reserved: [u8; 128],
}
#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, BorshDeserialize, BorshSerialize, Debug)]
pub struct TokenSwapSourcePod {
    pub discriminant: u8,
    pub _padding: [u8;7],
    pub address: Pubkey,
}
