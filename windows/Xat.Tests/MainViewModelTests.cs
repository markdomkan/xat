using System.Collections.Generic;
using System.Linq;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class MainViewModelTests
{
    readonly FakeCore _core = new();
    readonly FakeNotifier _notifier = new();
    readonly List<string> _opened = [];
    readonly MainViewModel _model;

    public MainViewModelTests() => _model = new(_core, new PlainRows(), _notifier, new FakeUpdates(), _opened.Add);

    [TestMethod]
    public void NotificationsAreShownOnceAfterRemovingTheOldOnes()
    {
        _core.Notifications = new(["Berta"], [new(Ana, "a", "Ana", null, "hi")]);
        _model.Refresh();
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { "remove Berta", "show hi" }, _notifier.Calls);
    }

    [TestMethod]
    public void HidingTheSidebarKeepsTheChatTheDraftAndTheSearch()
    {
        _core.ChatList = [Chat("Ana"), Chat("Berta")];
        _model.Refresh();
        _model.ChatList.Search = "ana";
        _model.Select("Ana");
        _model.Composer.Draft = "half written";
        _model.ToggleSidebar();
        _model.Refresh();
        Assert.IsFalse(_model.IsSidebarVisible);
        _model.ToggleSidebar();
        Assert.IsTrue(_model.IsSidebarVisible);
        Assert.AreEqual(("Ana", "half written", "ana", 1), (_model.Selected, _model.Composer.Draft, _model.ChatList.Search, _model.ChatList.Chats.Count));
    }

    [TestMethod]
    public void AChatStartsWithWhoeverTheSearchNames()
    {
        var joan = new NewChat("other/joan", "New chat with joan", "Other");
        _core.NewChatList = [joan];
        _model.Refresh();
        Assert.AreEqual(0, _model.ChatList.NewChats.Count);
        _model.ChatList.Search = "joan";
        Assert.AreEqual(joan, _model.ChatList.NewChats.Single());
        _model.Start(joan);
        Assert.AreEqual((joan.Id, "", 0), (_model.Selected, _model.ChatList.Search, _model.ChatList.NewChats.Count));
    }

    [TestMethod]
    public void AnAudioPlaysFromTheChosenPoint()
    {
        _core.ChatList = [Chat("Ana")];
        _core.MessageList = [Voice("a")];
        _model.Refresh();
        _model.Select("Ana");
        _model.Player.PlayFrom(_model.Conversation.Messages[0], 0.5);
        Assert.Contains("play a from 0.5", _core.Calls);
    }

    [TestMethod]
    public void TheOpenChatStaysReadWhenMessagesArrive()
    {
        _model.Select(Ana);
        _core.Calls.Clear();
        _core.ChatList = [Chat(Ana, unread: 1)];
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { $"open {Ana}" }, _core.Calls);
    }

    [TestMethod]
    public void DownloadedFilesOpenOnce()
    {
        _model.Select(Ana);
        _core.Files = [new FileItem("/a.pdf", MediaType.Document)];
        _model.Refresh();
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { "/a.pdf" }, _opened);
    }

    [TestMethod]
    public void TheReplyIsKeptIfTheVoiceNoteIsNotSent()
    {
        _core.MessageList = [Message("a")];
        _model.Select(Ana);
        _model.Conversation.ReplyToLast();
        _core.VoiceError = "Recording too short";
        _model.SendVoice();
        Assert.IsTrue(_model.Composer.IsReplying);
        Assert.AreEqual("Recording too short", _model.Toast.Text);
        _core.VoiceError = null;
        _model.SendVoice();
        Assert.IsFalse(_model.Composer.IsReplying);
    }

    [TestMethod]
    public void ChangingChatStartsOver()
    {
        _model.Select(Ana);
        _model.Composer.Draft = "typed";
        _model.Voice.Record();
        Assert.IsTrue(_model.Voice.IsActive);
        _model.Select("other");
        Assert.AreEqual("", _model.Composer.Draft);
        Assert.IsFalse(_model.Voice.IsActive);
        CollectionAssert.Contains(_core.Calls, "discard voice");
    }

    [TestMethod]
    public void ANewCodeForgetsTheLastAccount()
    {
        _core.ChatList = [Chat(Ana)];
        _model.Refresh();
        _model.Select(Ana);
        _model.Composer.Draft = "hi";
        _model.OpenSettings();
        Assert.IsTrue(_model.IsSettingsVisible && !_model.IsChatVisible);

        _core.AccountList = [Account(status: new CoreStatus.Linking(new LoginStep.Scan("code", 0)))];
        _core.ChatList = [];
        _model.Refresh();

        Assert.IsNull(_model.Selected);
        Assert.AreEqual("", _model.Composer.Draft);
        Assert.IsFalse(_model.IsSettingsOpen || _model.IsSettingsVisible);
    }

    [TestMethod]
    public void OnlyTheChatOfTheAccountThatGoesIsClosed()
    {
        _core.ChatChannels["Berta"] = "other";
        _core.AccountList = [Account(), Account("other", new CoreStatus.Unlinking())];
        _model.Select(Ana);
        Assert.AreEqual(Ana, _model.Selected);
        _model.Select("Berta");
        Assert.IsNull(_model.Selected);
    }

    [TestMethod]
    public void AnotherAccountIsLinkedInPlaceOfTheSettings()
    {
        _model.Refresh();
        _model.OpenSettings();
        _core.AccountList = [Account(), Account("other", new CoreStatus.Linking(new LoginStep.Wait()))];
        _model.Refresh();
        Assert.IsTrue(_model.IsLinkingVisible && !_model.IsSettingsVisible);
        _model.CloseSettings();
        Assert.IsTrue(_model.IsChatVisible && !_model.IsLinkingVisible);
        _model.OpenSettings();
        _core.AccountList = [Account(), Account("other")];
        _model.Refresh();
        Assert.IsTrue(_model.IsSettingsVisible && !_model.IsLinkingVisible);
    }

    [TestMethod]
    public void AChannelFiltersTheChatsUntilItsAccountGoes()
    {
        _core.Filters = [new(null, "All", null, 3), new("channel", "One", 1, 1), new("other", "Two", 2, 2)];
        _core.ChatList = [Chat("Ana"), Chat("Berta")];
        _core.ChatChannels["Berta"] = "other";
        _model.Refresh();
        Assert.IsTrue(_model.ChatList.HasFilters && _model.ChatList.Filters[0].IsChosen);

        _model.ChatList.Filter(_model.ChatList.Filters[2]);
        Assert.IsTrue(_model.ChatList.Filters[2].IsChosen && !_model.ChatList.Filters[0].IsChosen);
        Assert.AreEqual("Berta", _model.ChatList.Chats.Single().Id);

        _core.Filters = [];
        _model.Refresh();
        Assert.IsFalse(_model.ChatList.HasFilters);
        Assert.HasCount(2, _model.ChatList.Chats);
    }

    [TestMethod]
    public void TheOpenChatStaysReadThoughItIsFilteredOut()
    {
        _model.Select(Ana);
        _model.ChatList.Search = "Berta";
        _core.Calls.Clear();
        _core.ChatList = [Chat(Ana, unread: 1)];
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { $"open {Ana}" }, _core.Calls);
    }
}
