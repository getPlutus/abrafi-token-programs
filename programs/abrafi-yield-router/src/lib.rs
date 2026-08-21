use anchor_lang::prelude::*;

mod constants;
mod error;
mod events;
mod instructions;
mod state;

#[allow(unused_imports)]
use instructions::*;

include!("declare_id.rs");

#[program]
pub mod abrafi_yield_router {
    use super::*;

    pub fn initialize(
        ctx: Context<Initialize>,
        min_distribution_amount: u64,
    ) -> Result<()> {
        initialize_handler(ctx, min_distribution_amount)
    }

    pub fn add_recipient(
        ctx: Context<AddRecipient>,
        recipient_type: state::RecipientType,
        staking_program_id: Pubkey,
    ) -> Result<()> {
        add_recipient_handler(ctx, recipient_type, staking_program_id)
    }

    pub fn set_recipient_enabled(ctx: Context<SetRecipientEnabled>, index: u8, enabled: bool) -> Result<()> {
        set_recipient_enabled_handler(ctx, index, enabled)
    }

    pub fn distribute_yield<'a, 'b, 'c, 'info>(
        ctx: Context<'a, 'b, 'c, 'info, DistributeYield<'info>>,
    ) -> Result<()> {
        distribute_yield_handler(ctx)
    }

    pub fn set_distribute_enabled(
        ctx: Context<SetDistributeEnabled>,
        enabled: bool,
    ) -> Result<()> {
        set_distribute_enabled_handler(ctx, enabled)
    }

    pub fn update_authority(ctx: Context<UpdateAuthority>) -> Result<()> {
        update_authority_handler(ctx)
    }

    pub fn finalize_authority(ctx: Context<FinalizeAuthority>) -> Result<()> {
        finalize_authority_handler(ctx)
    }

    pub fn update_operations_authority(ctx: Context<UpdateOperationsAuthority>) -> Result<()> {
        update_operations_authority_handler(ctx)
    }

    pub fn update_min_distribution_amount(
        ctx: Context<UpdateMinDistributionAmount>,
        new_amount: u64,
    ) -> Result<()> {
        update_min_distribution_amount_handler(ctx, new_amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anchor_lang::solana_program::instruction::{AccountMeta, Instruction};
    use anchor_lang::solana_program::message::Message;
    use instructions::distribute_yield::validate_recipient_accounts;
    use state::{RecipientConfig, RecipientType};

    fn make_recipient(
        recipient_type: RecipientType,
        destination: Pubkey,
        balance_source: Pubkey,
    ) -> RecipientConfig {
        RecipientConfig {
            destination,
            recipient_type,
            balance_source,
            staking_program_id: Pubkey::default(),
            enabled: true,
        }
    }

    // ACCOUNT PAIR VALIDATION TESTS

    #[test]
    fn test_duplicate_account_is_writable_in_every_slot() {
        // An instruction that lists one account twice — read-only in the balance_source slot,
        // writable in the destination slot — compiles down to a single account key that is
        // writable, so the program sees is_writable == true in BOTH slots.
        let account = Pubkey::new_unique();
        let payer = Pubkey::new_unique();
        let instruction = Instruction::new_with_bytes(
            ID,
            &[],
            vec![
                AccountMeta::new_readonly(account, false),
                AccountMeta::new(account, false),
            ],
        );

        let message = Message::new(&[instruction], Some(&payer));
        let index = message.account_keys.iter().position(|key| *key == account).unwrap();

        assert_eq!(message.instructions[0].accounts, vec![index as u8, index as u8]);
        assert!(message.is_maybe_writable(index, None));
    }

    #[test]
    fn test_validate_recipient_accounts_liquid_staking_shares_one_account() {
        // LiquidStaking recipients store balance_source == destination, so the same writable
        // token account arrives in both slots.
        let account = Pubkey::new_unique();
        let recipient = make_recipient(RecipientType::LiquidStaking, account, account);

        assert!(validate_recipient_accounts(&recipient, &account, true, &account, true).is_ok());
    }

    #[test]
    fn test_validate_recipient_accounts_external_shares_one_account() {
        let account = Pubkey::new_unique();
        let recipient = make_recipient(RecipientType::External, account, account);

        assert!(validate_recipient_accounts(&recipient, &account, true, &account, true).is_ok());
    }

    #[test]
    fn test_validate_recipient_accounts_staking_rewards_balance_source_stays_read_only() {
        // StakingRewards reads total_staked from the staking program's state PDA — a separate
        // account that must never be passed as writable.
        let destination = Pubkey::new_unique();
        let balance_source = Pubkey::new_unique();
        let recipient =
            make_recipient(RecipientType::StakingRewards, destination, balance_source);

        assert!(
            validate_recipient_accounts(&recipient, &balance_source, false, &destination, true)
                .is_ok()
        );
        assert!(
            validate_recipient_accounts(&recipient, &balance_source, true, &destination, true)
                .is_err()
        );
    }

    #[test]
    fn test_validate_recipient_accounts_rejects_read_only_destination() {
        // The destination receives the CPI transfer, so it must be writable for every type.
        let account = Pubkey::new_unique();
        let liquid = make_recipient(RecipientType::LiquidStaking, account, account);
        assert!(validate_recipient_accounts(&liquid, &account, false, &account, false).is_err());

        let destination = Pubkey::new_unique();
        let balance_source = Pubkey::new_unique();
        let staking =
            make_recipient(RecipientType::StakingRewards, destination, balance_source);
        assert!(
            validate_recipient_accounts(&staking, &balance_source, false, &destination, false)
                .is_err()
        );
    }

    #[test]
    fn test_validate_recipient_accounts_rejects_unexpected_addresses() {
        let destination = Pubkey::new_unique();
        let balance_source = Pubkey::new_unique();
        let recipient =
            make_recipient(RecipientType::StakingRewards, destination, balance_source);

        // Wrong balance_source address.
        assert!(
            validate_recipient_accounts(
                &recipient,
                &Pubkey::new_unique(),
                false,
                &destination,
                true
            )
            .is_err()
        );
        // Wrong destination address.
        assert!(
            validate_recipient_accounts(
                &recipient,
                &balance_source,
                false,
                &Pubkey::new_unique(),
                true
            )
            .is_err()
        );
    }
}
