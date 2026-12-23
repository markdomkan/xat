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
    readonly FakeCore core = new();
    readonly FakeNotifier notifier = new();
    readonly List<string> opened = [];
    readonly MainViewModel model;

    public MainViewModelTests() => model = new(core, new PlainRows(), notifier, opened.Add);

    [TestMethod]
    public void EachStatusShowsItsScreen()
    {
        (CoreStatus Status, bool Starting, bool Pairing, bool Ready, string Message)[] cases =
        [
            (new CoreStatus.Starting(), true, false, false, ""),
            (new CoreStatus.Qr("code"), false, true, false, ""),
            (new CoreStatus.LoggedOut(), true, false, false, ""),
            (new CoreStatus.Syncing(), false, false, true, "Syncing chats…"),
            (new CoreStatus.Disconnected("offline"), false, false, true, "offline"),
            (new CoreStatus.Connected(), false, false, true, ""),
        ];
        foreach (var (status, starting, pairing, ready, message) in cases)
        {
            core.CurrentStatus = status;
            model.Refresh();
            Assert.AreEqual((starting, pairing, ready, message), (model.IsStarting, model.IsPairing, model.IsReady, model.StatusMessage));
        }
    }

    [TestMethod]
    public void OnlyTheChatsThatChangedGetANewRow()
    {
        core.ChatList = [Chat("Ana"), Chat("Berta")];
        model.Refresh();
        var (ana, berta) = (model.Chats[0], model.Chats[1]);
        core.ChatList = [Chat("Ana"), Chat("Berta", unread: 120)];
        model.Refresh();
        Assert.AreSame(ana, model.Chats[0]);
        Assert.AreNotSame(berta, model.Chats[1]);
        Assert.AreEqual("99+", model.Chats[1].Unread);
    }

    [TestMethod]
    public void NotificationsAreShownOnceAfterRemovingTheOldOnes()
    {
        core.Notifications = new(["Berta"], [new(Ana, "a", "Ana", null, "hi")]);
        model.Refresh();
        model.Refresh();
        CollectionAssert.AreEqual(new[] { "remove Berta", "show hi" }, notifier.Calls);
    }

    [TestMethod]
    public void HidingTheSidebarKeepsTheChatTheDraftAndTheSearch()
    {
        core.ChatList = [Chat("Ana"), Chat("Berta")];
        model.Refresh();
        model.Search = "ana";
        model.Select("Ana");
        model.Composer.Draft = "half written";
        model.ToggleSidebar();
        model.Refresh();
        Assert.IsFalse(model.IsSidebarVisible);
        model.ToggleSidebar();
        Assert.IsTrue(model.IsSidebarVisible);
        Assert.AreEqual(("Ana", "half written", "ana", 1), (model.Selected, model.Composer.Draft, model.Search, model.Chats.Count));
    }

    [TestMethod]
    public void SearchingFiltersTheChats()
    {
        core.ChatList = [Chat("Ana"), Chat("Berta")];
        model.Refresh();
        model.Search = "ber";
        CollectionAssert.AreEqual(new[] { "Berta" }, model.Chats.Select(c => c.Jid).ToArray());
    }

    [TestMethod]
    public void AnAudioPlaysFromTheChosenPoint()
    {
        core.ChatList = [Chat("Ana")];
        core.MessageList = [Message("a", media: Media(MediaType.Voice))];
        model.Refresh();
        model.Select("Ana");
        model.PlayFrom(model.Messages[0], 0.5);
        Assert.Contains("play a from 0.5", core.Calls);
    }

    [TestMethod]
    public void OnlyTheMessagesThatChangedGetANewRow()
    {
        var voice = Message("b", media: Media(MediaType.Voice, waveform: [1, 2]));
        core.MessageList = [Message("a"), voice];
        model.Select(Ana);
        var rows = model.Messages.ToArray();
        // The core builds the waveform again each time.
        var same = voice with { Media = Media(MediaType.Voice, waveform: [1, 2]) };
        core.MessageList = [Message("a", "edited"), same, Message("c")];
        model.Refresh();
        Assert.AreNotSame(rows[0], model.Messages[0]);
        Assert.AreSame(rows[1], model.Messages[1]);
        CollectionAssert.AreEqual(new[] { "a", "b", "c" }, model.Messages.Select(m => m.Id).ToArray());
    }

    [TestMethod]
    public void OnlyNewReactionsGiveTheMessageANewRow()
    {
        // The core builds the list again each time.
        static MessageItem With(params string[] names) => Message("a", reactions: [new ReactionItem("👍", false, names)]);
        core.MessageList = [With("Ana")];
        model.Select(Ana);
        var row = model.Messages[0];
        core.MessageList = [With("Ana")];
        model.Refresh();
        Assert.AreSame(row, model.Messages[0]);
        core.MessageList = [With("Ana", "Pol")];
        model.Refresh();
        Assert.AreEqual("👍 2", model.Messages[0].ReactionsText);
    }

    [TestMethod]
    public void AReactionGoesToItsMessage()
    {
        core.MessageList = [Message("a")];
        model.Select(Ana);
        core.Calls.Clear();
        model.React(model.Messages[0], "👍");
        CollectionAssert.AreEqual(new[] { "react a 👍" }, core.Calls);
    }

    [TestMethod]
    public void MessagesCanDisappearFromTheMiddle()
    {
        core.MessageList = [Message("a"), Message("b"), Message("c")];
        model.Select(Ana);
        core.MessageList = [Message("a"), Message("c")];
        model.Refresh();
        CollectionAssert.AreEqual(new[] { "a", "c" }, model.Messages.Select(m => m.Id).ToArray());
        core.MessageList = [];
        model.Refresh();
        Assert.IsEmpty(model.Messages);
    }

    [TestMethod]
    public void TheDayIsShownOnItsFirstMessage()
    {
        core.MessageList = [Message("a"), Message("b", ts: Noon + 60), Message("c", ts: Noon + 2 * 24 * 3600)];
        model.Select(Ana);
        CollectionAssert.AreEqual(new[] { true, false, true }, model.Messages.Select(m => m.FirstOfDay).ToArray());
    }

    [TestMethod]
    public void TheOpenChatStaysReadWhenMessagesArrive()
    {
        model.Select(Ana);
        core.Calls.Clear();
        core.ChatList = [Chat(Ana, unread: 1)];
        model.Refresh();
        CollectionAssert.AreEqual(new[] { $"open {Ana}" }, core.Calls);
    }

    [TestMethod]
    public void DownloadedFilesOpenOnce()
    {
        model.Select(Ana);
        core.Files = [new FileItem("/a.pdf", MediaType.Document)];
        model.Refresh();
        model.Refresh();
        CollectionAssert.AreEqual(new[] { "/a.pdf" }, opened);
    }

    [TestMethod]
    public void AQuotedMessageIsShownOrExplained()
    {
        core.MessageList = [Message("a"), Message("b")];
        model.Select(Ana);
        MessageRow? shown = null;
        model.ScrollRequested += row => shown = row;
        model.ShowQuoted("old");
        Assert.IsNull(shown);
        Assert.IsTrue(model.HasToast);
        model.ShowQuoted("a");
        Assert.AreEqual("a", shown?.Id);
    }

    [TestMethod]
    public void RepliesToTheLastMessageThatCanBeAnswered()
    {
        core.MessageList = [Message("a"), Message("b", deleted: true), Message("c", sending: true)];
        model.Select(Ana);
        model.ReplyToLast();
        Assert.AreEqual("a", model.Composer.ReplyingTo?.Id);
    }

    [TestMethod]
    public void TheReplyIsKeptIfTheVoiceNoteIsNotSent()
    {
        core.MessageList = [Message("a")];
        model.Select(Ana);
        model.ReplyToLast();
        core.VoiceError = "Recording too short";
        model.SendVoice();
        Assert.IsTrue(model.Composer.IsReplying);
        Assert.AreEqual("Recording too short", model.Toast);
        core.VoiceError = null;
        model.SendVoice();
        Assert.IsFalse(model.Composer.IsReplying);
    }

    [TestMethod]
    public void ChangingChatStartsOver()
    {
        model.Select(Ana);
        model.Composer.Draft = "typed";
        model.Record();
        Assert.IsTrue(model.Voice.IsActive);
        model.Select("other");
        Assert.AreEqual("", model.Composer.Draft);
        Assert.IsFalse(model.Voice.IsActive);
        CollectionAssert.Contains(core.Calls, "discard voice");
    }

    [TestMethod]
    public void APictureIsAskedForOnce()
    {
        var row = new ChatRow(Chat(Ana));
        model.Seen(row);
        model.Seen(row);
        CollectionAssert.AreEqual(new[] { $"avatar {Ana}" }, core.Calls);
    }

    [Fact]
    public void ANewCodeForgetsTheLastAccount()
    {
        var core = new FakeCore { ChatList = [Sample.Chat(Sample.Ana)] };
        var model = new MainViewModel(core, new PlainRows(), new FakeNotifier(), _ => { });
        model.Refresh();
        model.Select(Sample.Ana);
        model.Composer.Draft = "hi";
        model.OpenSettings();
        Assert.True(model.IsSettingsVisible && !model.IsChatVisible);

        core.CurrentStatus = new CoreStatus.Qr("code");
        core.ChatList = [];
        model.Refresh();

        Assert.Null(model.Selected);
        Assert.Equal("", model.Composer.Draft);
        Assert.False(model.IsSettingsOpen || model.IsSettingsVisible);
    }

    [Fact]
    public void LogsOutWarningWhenThePhoneCannotBeTold()
    {
        var core = new FakeCore();
        var model = new MainViewModel(core, new PlainRows(), new FakeNotifier(), _ => { });
        model.Refresh();
        Assert.DoesNotContain("offline", model.LogOutWarning);

        core.CurrentStatus = new CoreStatus.Disconnected("Reconnecting…");
        model.Refresh();
        Assert.Contains("offline", model.LogOutWarning);
        model.LogOut();
        Assert.Contains("log out", core.Calls);
        Assert.Equal("1.2.3", model.Version);
    }
}
