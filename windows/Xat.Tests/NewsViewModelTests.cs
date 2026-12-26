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
}
