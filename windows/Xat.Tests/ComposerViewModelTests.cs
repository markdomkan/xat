using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class ComposerViewModelTests
{
    readonly FakeCore _core = new();
    readonly OpenChat _openChat = new() { Id = Ana };
    readonly ComposerViewModel _composer;

    public ComposerViewModelTests() => _composer = new(_core, _openChat) { TakesFiles = true };

    [TestMethod]
    public void SendsTheTextTrimmedAndStartsOver()
    {
        _composer.StartReply(Message("a"));
        _composer.Draft = "  one\rtwo\r";
        _composer.Send();
        CollectionAssert.AreEqual(new[] { $"text one\ntwo to {Ana}, reply a, preview True" }, _core.Calls);
        Assert.AreEqual("", _composer.Draft);
        Assert.IsFalse(_composer.IsReplying);
    }

    [TestMethod]
    public void OnlyTextWhereTheChatTakesNoFiles()
    {
        _composer.TakesFiles = false;
        _composer.Attach(["/a.jpg"]);
        Assert.IsFalse(_composer.CanAttach || _composer.CanRecord || _composer.HasAttachments);
    }

    [TestMethod]
    public void WithoutTextItOffersToRecord()
    {
        _composer.Draft = "  ";
        Assert.IsTrue(_composer.CanRecord);
        _composer.Send();
        Assert.IsEmpty(_core.Calls);
    }

    [TestMethod]
    public void TheTextIsTheCaptionOfTheFiles()
    {
        _composer.Attach(["/a.jpg", "/b.jpg", "/a.jpg"]);
        Assert.AreEqual("Add a caption", _composer.Placeholder);
        _composer.Draft = "look";
        _composer.Send();
        CollectionAssert.AreEqual(new[] { "files /a.jpg /b.jpg caption look, reply -" }, _core.Calls);
        Assert.IsFalse(_composer.HasAttachments);
    }

    [TestMethod]
    [DataRow("/a photo.JPG", "a photo.JPG", AttachmentKind.Picture)]
    [DataRow("/a.mov", "a.mov", AttachmentKind.Video)]
    [DataRow("/a.ogg", "a.ogg", AttachmentKind.Audio)]
    [DataRow("/a.pdf", "a.pdf", AttachmentKind.Document)]
    public void AFileShowsItsNameAndKind(string path, string name, AttachmentKind kind)
    {
        _composer.Attach([path]);
        Assert.AreEqual((name, kind), (_composer.Attachments[0].Name, _composer.Attachments[0].Kind));
    }

    [TestMethod]
    public void AnEditIsSentOnlyIfTheTextChanged()
    {
        _composer.StartEdit(Message("a", "one\ntwo"));
        // The text box gives the same text back with its own line ends.
        _composer.Draft = "one\rtwo";
        _composer.Send();
        Assert.IsEmpty(_core.Calls);
        Assert.IsFalse(_composer.IsEditing);

        _composer.StartEdit(Message("a", "one"));
        _composer.Draft = "two";
        _composer.Send();
        CollectionAssert.AreEqual(new[] { "edit a two" }, _core.Calls);
    }

    [TestMethod]
    public void AReplyKeepsTheDraftButAnEditDoesNot()
    {
        _composer.Draft = "typed";
        _composer.StartReply(Message("a"));
        Assert.AreEqual("typed", _composer.Draft);

        _composer.StartEdit(Message("b", "old"));
        Assert.IsFalse(_composer.IsReplying);
        _composer.StartReply(Message("a"));
        Assert.AreEqual("", _composer.Draft);
        Assert.IsFalse(_composer.IsEditing);
    }

    [TestMethod]
    public void ADismissedLinkIsSentWithoutPreview()
    {
        _core.DraftLink = new DraftLink("xat.example", false, null);
        _composer.Draft = "see xat.example";
        Assert.IsTrue(_composer.Link.IsVisible);
        _composer.Link.Dismiss();
        _composer.Link.Refresh();
        Assert.IsFalse(_composer.Link.IsVisible);
        _composer.Send();
        CollectionAssert.AreEqual(new[] { $"text see xat.example to {Ana}, reply -, preview False" }, _core.Calls);
    }

    static MentionCandidate Person(string name) => new($"{name}-id", name, "", 0, null, name);

    [TestMethod]
    public void PickingSomeoneWritesTheirNameWhereTheCursorIs()
    {
        _core.People = [Person("Ana"), Person("Berta")];
        _composer.Draft = "🙂 @ tail";
        _composer.MoveCursor(4);
        Assert.HasCount(2, _composer.Mentions.Suggestions);
        _composer.Mentions.MoveSelection(-1);
        var moved = 0;
        _composer.CursorMoved += at => moved = at;
        _composer.Mention();
        Assert.AreEqual("🙂 @Berta  tail", _composer.Draft);
        Assert.AreEqual(10, moved);
        Assert.IsFalse(_composer.Mentions.HasSuggestions);
        _composer.Send();
        CollectionAssert.Contains(_core.Calls, $"text 🙂 @Berta  tail to {Ana}, reply -, preview True @Berta-id");
    }

    [TestMethod]
    public void AClosedListStaysClosedForThatAt()
    {
        _core.People = [Person("Ana")];
        _composer.Draft = "@";
        _composer.Mentions.Dismiss();
        _composer.Draft = "@A";
        Assert.IsFalse(_composer.Mentions.HasSuggestions);
        _composer.Draft = "@A @";
        Assert.IsTrue(_composer.Mentions.HasSuggestions);
        _composer.StartOver();
        Assert.IsFalse(_composer.Mentions.HasSuggestions);
    }

    [TestMethod]
    public void AttachingFilesHidesTheLink()
    {
        _core.DraftLink = new DraftLink("xat.example", false, null);
        _composer.Draft = "xat.example";
        _composer.Attach(["/a.jpg"]);
        Assert.IsFalse(_composer.Link.IsVisible);
        _composer.Detach(new("/a.jpg"));
        Assert.IsTrue(_composer.Link.IsVisible);
    }
}
