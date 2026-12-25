using System.IO;
using System.Threading.Tasks;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Tests;

[TestClass]
public class UpdatesViewModelTests
{
    readonly FakeUpdates _updates = new();
    readonly UpdatesViewModel _model;

    public UpdatesViewModelTests() => _model = new(_updates);

    [TestMethod]
    public void WhileCheckingItCannotBeAskedAgain()
    {
        _updates.Newest = new TaskCompletionSource<string?>().Task;
        _ = _model.CheckAsync();
        Assert.IsFalse(_model.CanCheck);
        Assert.AreEqual(Texts.T(TextKey.CheckingForUpdates), _model.Message);
    }

    [TestMethod]
    public async Task SaysThatThereIsNothingNewer()
    {
        await _model.CheckAsync();
        Assert.AreEqual(Texts.T(TextKey.UpToDate), _model.Message);
        Assert.IsTrue(_model.CanCheck);
        Assert.IsFalse(_model.IsReady);
    }

    [TestMethod]
    public async Task OffersToRestartForANewVersion()
    {
        _updates.Newest = Task.FromResult<string?>("9.0.0");
        await _model.CheckAsync();
        Assert.IsTrue(_model.IsReady);
        Assert.IsFalse(_model.IsCheckVisible);
        Assert.AreEqual(Texts.T(TextKey.UpdateReady, "9.0.0"), _model.Message);
    }

    [TestMethod]
    public async Task SaysThatItCouldNotCheckAndLetsTryAgain()
    {
        _updates.Newest = Task.FromException<string?>(new IOException("offline"));
        await _model.CheckAsync();
        Assert.AreEqual(Texts.T(TextKey.UpdateCheckFailed), _model.Message);
        Assert.IsTrue(_model.CanCheck);
    }

    [TestMethod]
    public void ACopyThatCannotUpdateItselfOffersNothing()
    {
        _updates.CanUpdate = false;
        Assert.IsFalse(_model.IsCheckVisible);
        Assert.IsFalse(_model.HasMessage);
    }
}
