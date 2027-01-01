using System.Linq;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class ChatListViewModelTests
{
    readonly FakeCore _core = new();
    readonly MainViewModel _model;

    public ChatListViewModelTests() => _model = new(_core, new PlainRows(), new FakeNotifier(), new FakeUpdates(), _ => { });

    [TestMethod]
    public void OnlyTheChatsThatChangedGetANewRow()
    {
        _core.ChatList = [Chat("Ana"), Chat("Berta")];
        _model.Refresh();
        var (ana, berta) = (_model.ChatList.Chats[0], _model.ChatList.Chats[1]);
        _core.ChatList = [Chat("Ana"), Chat("Berta", unread: 120)];
        _model.Refresh();
        Assert.AreSame(ana, _model.ChatList.Chats[0]);
        Assert.AreNotSame(berta, _model.ChatList.Chats[1]);
        Assert.AreEqual("99+", _model.ChatList.Chats[1].Unread);
    }

    [TestMethod]
    public void SearchingFiltersTheChats()
    {
        _core.ChatList = [Chat("Ana"), Chat("Berta")];
        _model.Refresh();
        _model.ChatList.Search = "ber";
        CollectionAssert.AreEqual(new[] { "Berta" }, _model.ChatList.Chats.Select(c => c.Id).ToArray());
    }

    [TestMethod]
    public void SomeoneNewIsNamedInTheSearchOfEveryChannel()
    {
        _core.Filters = [new(null, "", null, 0), new("channel", "", null, 0), new("other", "", null, 0)];
        _model.Refresh();
        Assert.IsFalse(_model.ChatList.CanStartChats);
        _core.NewChatList = [new("other/joan", "", "")];
        _model.Refresh();
        Assert.IsTrue(_model.ChatList.CanStartChats);
        _model.ChatList.Filter(_model.ChatList.Filters[1]);
        _model.ChatList.Search = "ana";
        _model.ChatList.NameSomeone();
        Assert.IsTrue(_model.ChatList.ShowsNewChatHint && _model.ChatList.Filters[0].IsChosen);
        _model.ChatList.Search = "j";
        Assert.IsFalse(_model.ChatList.ShowsNewChatHint);
    }

    [TestMethod]
    public void APictureIsAskedForOnce()
    {
        var row = new ChatRow(Chat(Ana));
        _model.ChatList.Seen(row);
        _model.ChatList.Seen(row);
        CollectionAssert.AreEqual(new[] { $"avatar {Ana}" }, _core.Calls);
    }
}
