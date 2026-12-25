using Xat.ViewModels;
using Xunit;
using uniffi.xat_core;

namespace Xat.Tests;

public class NewsViewModelTests
{
    [Fact]
    public void TheNewsTakeThePlaceOfTheChatsUntilTheyAreDismissed()
    {
        var core = new FakeCore { Releases = [new ReleaseItem("1.2.3", "", [])] };
        var model = new MainViewModel(core, new PlainRows(), new FakeNotifier(), _ => { });
        model.Refresh();
        Assert.True(model.IsNewsVisible);
        Assert.False(model.IsChatVisible);

        model.News.Dismiss();
        Assert.False(model.IsNewsVisible);
        Assert.True(model.IsChatVisible);
    }
}
