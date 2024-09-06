declare_id!("LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo");

anchor_gen::generate_cpi_crate!(
    idl_path = "./meteora_dlmm.json",
    zero_copy(
        LbPair,
        StaticParameters,
        VariableParameters,
        RewardInfo,
        ProtocolFee,
        Position,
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
    ),
    c_packed_8_representation(BinArray, Bin, Position, PositionV2, UserRewardInfo, FeeInfo),
);
