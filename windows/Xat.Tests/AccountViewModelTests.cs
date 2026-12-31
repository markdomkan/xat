using System;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class AccountViewModelTests
{
    readonly FakeCore _core = new();
    readonly MainViewModel _model;

    public AccountViewModelTests() => _model = new(_core, new PlainRows(), new FakeNotifier(), new FakeUpdates(), _ => { });

    [TestMethod]
    public void EachStatusShowsItsScreen()
    {
        (CoreStatus Status, bool Starting, bool Pairing, bool Ready, string Message)[] cases =
        [
            (new CoreStatus.Starting(), true, false, false, ""),
            (new CoreStatus.Qr("code", 0), false, true, false, ""),
            (new CoreStatus.QrExpired(), false, true, false, ""),
            (new CoreStatus.Unlinked(false), true, false, false, ""),
            (new CoreStatus.Linking(), true, false, false, ""),
            (new CoreStatus.Unlinking(), true, false, false, ""),
            (new CoreStatus.Syncing(), false, false, true, "Syncing chats…"),
            (new CoreStatus.Disconnected("offline"), false, false, true, "offline"),
            (new CoreStatus.Connected(), false, false, true, ""),
        ];
        foreach (var (status, starting, pairing, ready, message) in cases)
        {
            _core.CurrentStatus = status;
            _model.Refresh();
            Assert.AreEqual((starting, pairing, ready, message), (_model.Account.IsStarting, _model.Account.IsPairing, _model.Account.IsReady, _model.Account.StatusMessage));
        }
    }

    [TestMethod]
    public void ThePairingCodeCountsDownUntilItExpires()
    {
        _core.CurrentStatus = new CoreStatus.Qr("code", 1_000);
        _model.Refresh();
        _model.Account.UpdateQrCountdown(DateTimeOffset.FromUnixTimeSeconds(840));
        Assert.AreEqual("Expires in 2:40", _model.Account.QrCountdown);
        _model.Account.UpdateQrCountdown(DateTimeOffset.FromUnixTimeSeconds(1_005));
        Assert.AreEqual("Expires in 0:00", _model.Account.QrCountdown);

        _core.CurrentStatus = new CoreStatus.QrExpired();
        _model.Refresh();
        Assert.AreEqual((false, true), (_model.Account.HasQr, _model.Account.IsQrExpired));
        _model.Account.RequestNewQr();
        CollectionAssert.Contains(_core.Calls, $"link {Channel}");
    }

    [TestMethod]
    public void LogsOutWarningWhenThePhoneCannotBeTold()
    {
        _model.Refresh();
        Assert.DoesNotContain(Texts.T(TextKey.LogOutOffline), _model.Account.LogOutWarning);

        _core.CurrentStatus = new CoreStatus.Disconnected("Reconnecting…");
        _model.Refresh();
        Assert.Contains(Texts.T(TextKey.LogOutOffline), _model.Account.LogOutWarning);
        _model.Account.LogOut();
        CollectionAssert.Contains(_core.Calls, $"log out of {Channel}");
        Assert.AreEqual("1.2.3", _model.Version);
    }
}
