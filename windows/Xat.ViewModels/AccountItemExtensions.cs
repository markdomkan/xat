using System.Linq;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>What the status of an account means for the window.</summary>
public static class AccountItemExtensions
{
    extension(AccountItem account)
    {
        /// <summary>There is an account, connected or not.</summary>
        public bool IsLinked => account.Status is CoreStatus.Syncing or CoreStatus.Connected or CoreStatus.Disconnected;

        /// <summary>The user chose the channel, and still has to link the account.</summary>
        public bool IsLinking => account.LoginStep != null;

        /// <summary>What the user has to do now to log in, while they are linking the account.</summary>
        public LoginStep? LoginStep => (account.Status as CoreStatus.Linking)?.Step;

        /// <summary>
        /// The same channel in the same status. The records hold arrays, so two equal ones are different.
        /// </summary>
        public bool IsSameAs(AccountItem other) =>
            account.Channel == other.Channel && (Equals(account.Status, other.Status) || AsksForTheSameForm(account.LoginStep, other.LoginStep));

        /// <summary>What the user should know of its connection, if anything.</summary>
        public string? StatusMessage => account.Status is CoreStatus.Syncing or CoreStatus.Disconnected ? account.StatusText : null;
    }

    static bool AsksForTheSameForm(LoginStep? step, LoginStep? other) =>
        step is LoginStep.Fill a && other is LoginStep.Fill b
        && a.Error == b.Error && a.IsSending == b.IsSending && a.Fields.SequenceEqual(b.Fields);
}
