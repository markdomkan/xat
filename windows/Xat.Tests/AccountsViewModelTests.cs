using System;
using System.Linq;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class AccountsViewModelTests
{
    static readonly CoreStatus Qr = new CoreStatus.Qr("code", 1_000);

    readonly FakeCore _core = new();
    readonly AccountsViewModel _accounts;

    public AccountsViewModelTests() => _accounts = new(_core);

    void Show(params AccountItem[] accounts)
    {
        _core.AccountList = accounts;
        _accounts.Refresh();
    }

    AccountsScreen Screen() =>
        _accounts.IsStarting ? AccountsScreen.Starting
        : _accounts.IsChoosing ? AccountsScreen.Choosing
        : _accounts.IsLinking ? AccountsScreen.Linking
        : AccountsScreen.Ready;

    [TestMethod]
    public void EachStatusShowsItsScreen()
    {
        Assert.AreEqual(AccountsScreen.Starting, Screen());
        (CoreStatus Status, AccountsScreen Screen, string Message)[] cases =
        [
            (new CoreStatus.Starting(), AccountsScreen.Starting, ""),
            (new CoreStatus.Unlinked(false), AccountsScreen.Choosing, ""),
            (new CoreStatus.Linking(), AccountsScreen.Linking, ""),
            (Qr, AccountsScreen.Linking, ""),
            (new CoreStatus.QrExpired(), AccountsScreen.Linking, ""),
            (new CoreStatus.Syncing(), AccountsScreen.Ready, "Syncing chats…"),
            (new CoreStatus.Disconnected("offline"), AccountsScreen.Ready, "offline"),
            (new CoreStatus.Connected(), AccountsScreen.Ready, ""),
            (new CoreStatus.Unlinking(), AccountsScreen.Choosing, ""),
        ];
        foreach (var (status, screen, message) in cases)
        {
            Show(Account("a", status));
            Assert.AreEqual((screen, message), (Screen(), _accounts.StatusMessage), status.ToString());
        }
    }

    [TestMethod]
    public void OneLinkedAccountIsEnoughForTheChats()
    {
        Show(Account("a", Qr), Account("b", new CoreStatus.Unlinked(false)));
        Assert.IsTrue(_accounts.IsLinking);
        Show(Account("a", Qr), Account("b"));
        Assert.IsTrue(_accounts.IsReady);
        Assert.AreEqual("a", _accounts.Linking.Account?.Channel);
    }

    [TestMethod]
    public void AChannelCanBeChosenUnlessItsAccountIsBeingDeleted()
    {
        Show(Account("a", new CoreStatus.Unlinked(true)), Account("b", new CoreStatus.Unlinking()));
        Assert.IsTrue(_accounts.Channels[0].CanLink && !_accounts.Channels[1].CanLink);
        Assert.AreEqual(Texts.T(TextKey.LoggedOutTitle), _accounts.Channels[0].Detail);
        _accounts.Link(_accounts.Channels[0]);
        CollectionAssert.AreEqual(new[] { "link a" }, _core.Calls);
    }

    [TestMethod]
    public void TheListIsTheSameWhileNothingChanges()
    {
        Show(Account("a"));
        var before = _accounts.Channels;
        Show(Account("a"));
        Assert.AreSame(before, _accounts.Channels);
    }

    [TestMethod]
    public void TheCodeCountsDownUntilItExpires()
    {
        var linking = _accounts.Linking;
        Show(Account("a", Qr) with { LinkSteps = ["Open", "Scan"] });
        linking.UpdateCountdown(DateTimeOffset.FromUnixTimeSeconds(840));
        Assert.AreEqual("Expires in 2:40", linking.Countdown);
        linking.UpdateCountdown(DateTimeOffset.FromUnixTimeSeconds(1_005));
        Assert.AreEqual("Expires in 0:00", linking.Countdown);
        CollectionAssert.AreEqual(new[] { "1. Open", "2. Scan" }, linking.Steps.ToArray());

        Show(Account("a", new CoreStatus.QrExpired()));
        Assert.IsTrue(!linking.HasCode && linking.IsCodeExpired);
        linking.RequestNewCode();
        linking.Cancel();
        CollectionAssert.AreEqual(new[] { "link a", "cancel linking a" }, _core.Calls);
    }

    [TestMethod]
    public void LoggingOutWarnsWhenThePhoneCannotBeTold()
    {
        var offline = Account("a", new CoreStatus.Disconnected("Reconnecting…"));
        Assert.DoesNotContain(Texts.T(TextKey.LogOutOffline), Account("a").LogOutWarning);
        Assert.Contains(Texts.T(TextKey.LogOutOffline), offline.LogOutWarning);
        _accounts.LogOut(offline);
        CollectionAssert.AreEqual(new[] { "log out of a" }, _core.Calls);
    }
}
