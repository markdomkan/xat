using System.Collections.Generic;
using System.Collections.Specialized;
using System.Linq;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class ConversationViewModelTests
{
    readonly FakeCore _core = new();
    readonly MainViewModel _model;

    public ConversationViewModelTests() => _model = new(_core, new PlainRows(), new FakeNotifier(), new FakeUpdates(), _ => { });

    [TestMethod]
    public void OnlyTheMessagesThatChangedGetANewRow()
    {
        var voice = Message("b") with { Media = Media(MediaType.Voice) with { Waveform = [1, 2] } };
        _core.MessageList = [Message("a"), voice];
        _model.Select(Ana);
        var rows = _model.Conversation.Messages.ToArray();
        // The core builds the waveform again each time.
        var same = voice with { Media = Media(MediaType.Voice) with { Waveform = [1, 2] } };
        _core.MessageList = [Message("a", "edited"), same, Message("c")];
        _model.Refresh();
        Assert.AreNotSame(rows[0], _model.Conversation.Messages[0]);
        Assert.AreSame(rows[1], _model.Conversation.Messages[1]);
        CollectionAssert.AreEqual(new[] { "a", "b", "c" }, _model.Conversation.Messages.Select(m => m.Id).ToArray());
    }

    [TestMethod]
    public void OnlyNewReactionsGiveTheMessageANewRow()
    {
        // The core builds the list again each time.
        static MessageItem With(params string[] names) => Message("a") with { Reactions = [new ReactionItem("👍", false, names)] };
        _core.MessageList = [With("Ana")];
        _model.Select(Ana);
        var row = _model.Conversation.Messages[0];
        _core.MessageList = [With("Ana")];
        _model.Refresh();
        Assert.AreSame(row, _model.Conversation.Messages[0]);
        _core.MessageList = [With("Ana", "Pol")];
        _model.Refresh();
        Assert.AreEqual("👍 2", _model.Conversation.Messages[0].ReactionsText);
    }

    [TestMethod]
    public void TheProgressOfATranscriptKeepsTheRow()
    {
        static MessageItem Audio(string? transcribing, string? transcript = null) =>
            Message("a", "") with { Media = Media(MediaType.Voice) with { Waveform = [1, 2], Transcribing = transcribing, Transcript = transcript } };
        _core.MessageList = [Audio(null)];
        _model.Select(Ana);
        var row = _model.Conversation.Messages[0];
        var changes = 0;
        _model.Conversation.Messages.CollectionChanged += (_, _) => changes++;
        var redrawn = new List<string?>();
        row.PropertyChanged += (_, e) => redrawn.Add(e.PropertyName);
        foreach (var fresh in new[] { Audio("1 %"), Audio("2 %"), Audio(null, "Hello") })
        {
            _core.MessageList = [fresh];
            _model.Refresh();
            Assert.AreEqual(fresh.Media!.Transcribing ?? fresh.Media.Transcript, row.Transcript);
        }
        Assert.AreEqual(0, changes);
        CollectionAssert.Contains(redrawn, nameof(MessageRow.Transcript));
        CollectionAssert.Contains(redrawn, nameof(MessageRow.HasTranscript));
        Assert.AreEqual("Hello", row.TextToCopy);
    }

    [TestMethod]
    public void AReactionGoesToItsMessage()
    {
        _core.MessageList = [Message("a")];
        _model.Select(Ana);
        _core.Calls.Clear();
        _model.Conversation.React(_model.Conversation.Messages[0], "👍");
        CollectionAssert.AreEqual(new[] { "react a 👍" }, _core.Calls);
    }

    [TestMethod]
    public void MessagesCanDisappearFromTheMiddle()
    {
        _core.MessageList = [Message("a"), Message("b"), Message("c")];
        _model.Select(Ana);
        _core.MessageList = [Message("a"), Message("c")];
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { "a", "c" }, _model.Conversation.Messages.Select(m => m.Id).ToArray());
        _core.MessageList = [];
        _model.Refresh();
        Assert.IsEmpty(_model.Conversation.Messages);
    }

    [TestMethod]
    public void NewMessagesNeverEmptyTheList()
    {
        _core.MessageList = [Message("a"), Message("b"), Message("c")];
        _model.Select(Ana);
        var rows = _model.Conversation.Messages.ToArray();
        var emptied = false;
        _model.Conversation.Messages.CollectionChanged += (_, e) => emptied |= e.Action == NotifyCollectionChangedAction.Reset;
        // The oldest one leaves, as in a long conversation.
        _core.MessageList = [Message("b"), Message("c"), Message("d")];
        _model.Refresh();
        Assert.AreSame(rows[2], _model.Conversation.Messages[1]);
        // One arrives late, between the others.
        _core.MessageList = [Message("b"), Message("late"), Message("c"), Message("d")];
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { "b", "late", "c", "d" }, _model.Conversation.Messages.Select(m => m.Id).ToArray());
        // Two change places.
        _core.MessageList = [Message("b"), Message("c"), Message("late"), Message("d")];
        _model.Refresh();
        CollectionAssert.AreEqual(new[] { "b", "c", "late", "d" }, _model.Conversation.Messages.Select(m => m.Id).ToArray());
        Assert.IsFalse(emptied);
    }

    [TestMethod]
    public void TheDayIsShownOnItsFirstMessage()
    {
        _core.MessageList = [Message("a"), Message("b") with { Ts = Noon + 60 }, Message("c") with { Ts = Noon + 2 * 24 * 3600 }];
        _model.Select(Ana);
        CollectionAssert.AreEqual(new[] { true, false, true }, _model.Conversation.Messages.Select(m => m.IsFirstOfDay).ToArray());
    }

    [TestMethod]
    public void AQuotedMessageIsShownOrExplained()
    {
        _core.MessageList = [Message("a"), Message("b")];
        _model.Select(Ana);
        MessageRow? shown = null;
        _model.Conversation.ScrollRequested += row => shown = row;
        _model.Conversation.ShowQuoted("old");
        Assert.IsNull(shown);
        Assert.IsTrue(_model.Toast.IsVisible);
        _model.Conversation.ShowQuoted("a");
        Assert.AreEqual("a", shown?.Id);
    }

    [TestMethod]
    public void RepliesToTheLastMessageThatCanBeAnswered()
    {
        _core.MessageList = [Message("a"), Message("b") with { CanReply = false }];
        _model.Select(Ana);
        _model.Conversation.ReplyToLast();
        Assert.AreEqual("a", _model.Composer.ReplyingTo?.Id);
    }
}
