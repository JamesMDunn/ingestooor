declare_id!("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo");

anchor_gen::generate_cpi_crate!(
    idl_path = "./meteora_dlmm.json",
    borsh(FeeInfo, UserRewardInfo),
    zero_copy(
        LbPair,
        StaticParameters,
        VariableParameters,
        RewardInfo,
        ProtocolFee,
        PositionV2,
        UserRewardInfo,
        FeeInfo,
        BinArray,
        Bin,
    ),
    c_align_8_representation(
        LbPair,
        StaticParameters,
        VariableParameters,
        RewardInfo,
        ProtocolFee,
        PositionV2,
        UserRewardInfo,
        FeeInfo,
    ),
    c_packed_8_representation(
        BinArray,
        Bin
    )
);
