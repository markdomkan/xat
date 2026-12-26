using System.Threading.Tasks;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Tests;

[TestClass]
public class NewsViewModelTests
{
    [TestMethod]
    public void TheNewsTakeThePlaceOfTheChatsUntilTheyAreDismissed()
    {
        var core = new FakeCore { Releases = [new ReleaseItem("1.2.3", "", [])] };
        var model = new MainViewModel(core, new PlainRows(), new FakeNotifier(), new FakeUpdates(), _ => { });
        model.Refresh();
        Assert.IsTrue(model.IsNewsVisible);
        Assert.IsFalse(model.IsChatVisible);

        model.News.Dismiss();
        Assert.IsFalse(model.IsNewsVisible);
        Assert.IsTrue(model.IsChatVisible);
    }

    [TestMethod]
    public async Task TheNewsCanBeReadAgain()
    {
        var core = new FakeCore();
        var model = new MainViewModel(core, new PlainRows(), new FakeNotifier(), new FakeUpdates(), _ => { });
        model.Refresh();
        model.OpenSettings();
        await model.News.RecallAsync();
        Assert.IsTrue(model.News.HasFailed && model.IsSettingsVisible);

        core.PublishedNews = [new ReleaseItem("1.2.3", "", [])];
        await model.News.RecallAsync();
        Assert.IsTrue(model.IsNewsVisible && !model.News.HasFailed);

        model.News.Dismiss();
        Assert.IsTrue(model.IsSettingsVisible);
    }
}
