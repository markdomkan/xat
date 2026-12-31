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
    static readonly CoreStatus Scan = new CoreStatus.Linking(new LoginStep.Scan("code", 1_000));
    /// <summary>With new arrays each time, as the core gives them.</summary>
    static CoreStatus.Linking Fill(string? error = null, bool isSending = false) =>
        new(new LoginStep.Fill([new("Name", false), new("Password", true)], error, isSending));
    static readonly CoreStatus TooLate = new CoreStatus.Linking(new LoginStep.StartAgain());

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
            (new CoreStatus.Linking(new LoginStep.Wait()), AccountsScreen.Linking, ""),
            (Scan, AccountsScreen.Linking, ""),
            (TooLate, AccountsScreen.Linking, ""),
            (new CoreStatus.Syncing(), AccountsScreen.Ready, "in words"),
            (new CoreStatus.Disconnected("offline"), AccountsScreen.Ready, "in words"),
            (new CoreStatus.Connected(), AccountsScreen.Ready, ""),
            (new CoreStatus.Unlinking(), AccountsScreen.Choosing, ""),
        ];
        foreach (var (status, screen, message) in cases)
        {
            Show(Account("a", status) with { StatusText = "in words" });
            Assert.AreEqual((screen, message), (Screen(), _accounts.StatusMessage), status.ToString());
        }
    }

    [TestMethod]
    public void OneLinkedAccountIsEnoughForTheChats()
    {
        Show(Account("a", Scan), Account("b", new CoreStatus.Unlinked(false)));
        Assert.IsTrue(_accounts.IsLinking);
        Show(Account("a", Scan), Account("b"));
        Assert.IsTrue(_accounts.IsReady);
        Assert.AreEqual("a", _accounts.Linking.Account?.Channel);
    }

    [TestMethod]
    public void AChannelCanBeChosenUnlessItsAccountIsBeingDeleted()
    {
        Show(Account("a", new CoreStatus.Unlinked(true)) with { StatusText = "ended" }, Account("b", new CoreStatus.Unlinking()), Account("c"));
        CollectionAssert.AreEqual(new[] { true, false, false }, _accounts.Channels.Select(c => c.CanLink).ToArray());
        CollectionAssert.AreEqual(new[] { false, true, false }, _accounts.Channels.Select(c => c.IsBusy).ToArray());
        CollectionAssert.AreEqual(new[] { false, false, true }, _accounts.Channels.Select(c => c.CanLogOut).ToArray());
        Assert.AreEqual("ended", _accounts.Channels[0].Detail);
        _accounts.Link(_accounts.Channels[0]);
        _accounts.LogOut(_accounts.Channels[2]);
        CollectionAssert.AreEqual(new[] { "link a", "log out of c" }, _core.Calls);
    }

    [TestMethod]
    public void TheListIsTheSameWhileNothingChanges()
    {
        foreach (var status in new Func<CoreStatus>[] { () => new CoreStatus.Connected(), () => Fill() })
        {
            Show(Account("a", status()));
            var before = _accounts.Channels;
            Show(Account("a", status()));
            Assert.AreSame(before, _accounts.Channels);
        }
    }

    [TestMethod]
    public void WhatIsWrittenStaysUntilTheUserIsIn()
    {
        var form = _accounts.Linking.Form;
        Show(Account("a", Fill()));
        Assert.IsTrue(form.IsActive && form.CanSubmit && !form.HasError);
        Assert.IsTrue(form.Fields[0].IsVisible && form.Fields[1].IsSecret);
        form.Fields[0].Answer = "ana";
        form.Fields[1].Answer = "secret";
        form.Submit();
        CollectionAssert.AreEqual(new[] { "submit ana, secret to a" }, _core.Calls);

        Show(Account("a", Fill(isSending: true)));
        Assert.IsFalse(form.CanSubmit);
        Show(Account("a", Fill("wrong")));
        Assert.IsTrue(form.CanSubmit && form.HasError);
        Assert.AreEqual("ana", form.Fields[0].Answer);

        Show(Account("a"));
        Assert.IsFalse(form.IsActive || form.HasError);
        Show(Account("a", Fill()));
        Assert.AreEqual("", form.Fields[1].Answer);
    }

    [TestMethod]
    public void TheCodeCountsDownUntilItExpires()
    {
        var linking = _accounts.Linking;
        Show(Account("a", Scan) with { LinkSteps = ["Open", "Scan"] });
        linking.UpdateCountdown(DateTimeOffset.FromUnixTimeSeconds(840));
        Assert.AreEqual("Expires in 2:40", linking.Countdown);
        linking.UpdateCountdown(DateTimeOffset.FromUnixTimeSeconds(1_005));
        Assert.AreEqual("Expires in 0:00", linking.Countdown);
        CollectionAssert.AreEqual(new[] { "1. Open", "2. Scan" }, linking.Steps.ToArray());

        Show(Account("a", TooLate));
        Assert.IsTrue(!linking.HasCode && linking.IsTooLate);
        linking.StartAgain();
        linking.Cancel();
        CollectionAssert.AreEqual(new[] { "link a", "cancel linking a" }, _core.Calls);
    }
}
