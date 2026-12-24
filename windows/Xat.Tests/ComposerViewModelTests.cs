using Microsoft.VisualStudio.TestTools.UnitTesting;
using uniffi.xat_core;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class ComposerViewModelTests
{
    readonly FakeCore core = new();
    readonly ComposerViewModel composer;

    public ComposerViewModelTests()
    {
        composer = new(core);
        composer.Open(Ana);
        composer.TakesFiles = true;
    }

    [TestMethod]
    public void SendsTheTextTrimmedAndStartsOver()
    {
        composer.StartReply(Message("a"));
        composer.Draft = "  one\rtwo\r";
        composer.Send();
        CollectionAssert.AreEqual(new[] { $"text one\ntwo to {Ana}, reply a, preview True" }, core.Calls);
        Assert.AreEqual("", composer.Draft);
        Assert.IsFalse(composer.IsReplying);
    }

    [TestMethod]
    public void OnlyTextWhereTheChatTakesNoFiles()
    {
        composer.TakesFiles = false;
        composer.Attach(["/a.jpg"]);
        Assert.IsFalse(composer.CanAttach || composer.CanRecord || composer.HasAttachments);
    }

    [TestMethod]
    public void WithoutTextItOffersToRecord()
    {
        composer.Draft = "  ";
        Assert.IsTrue(composer.CanRecord);
        composer.Send();
        Assert.IsEmpty(core.Calls);
    }

    [TestMethod]
    public void TheTextIsTheCaptionOfTheFiles()
    {
        composer.Attach(["/a.jpg", "/b.jpg", "/a.jpg"]);
        Assert.AreEqual("Add a caption", composer.Placeholder);
        composer.Draft = "look";
        composer.Send();
        CollectionAssert.AreEqual(new[] { "files /a.jpg /b.jpg caption look, reply -" }, core.Calls);
        Assert.IsFalse(composer.HasAttachments);
    }

    [TestMethod]
    public void AnEditIsSentOnlyIfTheTextChanged()
    {
        composer.StartEdit(Message("a", "one\ntwo"));
        // The text box gives the same text back with its own line ends.
        composer.Draft = "one\rtwo";
        composer.Send();
        Assert.IsEmpty(core.Calls);
        Assert.IsFalse(composer.IsEditing);

        composer.StartEdit(Message("a", "one"));
        composer.Draft = "two";
        composer.Send();
        CollectionAssert.AreEqual(new[] { "edit a two" }, core.Calls);
    }

    [TestMethod]
    public void AReplyKeepsTheDraftButAnEditDoesNot()
    {
        composer.Draft = "typed";
        composer.StartReply(Message("a"));
        Assert.AreEqual("typed", composer.Draft);

        composer.StartEdit(Message("b", "old"));
        Assert.IsFalse(composer.IsReplying);
        composer.StartReply(Message("a"));
        Assert.AreEqual("", composer.Draft);
        Assert.IsFalse(composer.IsEditing);
    }

    [TestMethod]
    public void ADismissedLinkIsSentWithoutPreview()
    {
        core.Link = new DraftLink("xat.example", false, null);
        composer.Draft = "see xat.example";
        Assert.IsTrue(composer.HasLink);
        composer.DismissLink();
        composer.RefreshLink();
        Assert.IsFalse(composer.HasLink);
        composer.Send();
        CollectionAssert.AreEqual(new[] { $"text see xat.example to {Ana}, reply -, preview False" }, core.Calls);
    }

    static MentionCandidate Person(string name) => new($"{name}@lid", name, "", 0, null, name);

    [TestMethod]
    public void PickingSomeoneWritesTheirNameWhereTheCursorIs()
    {
        core.People = [Person("Ana"), Person("Berta")];
        composer.Draft = "🙂 @ tail";
        composer.Cursor = 4;
        Assert.HasCount(2, composer.Suggestions);
        composer.MoveSuggestion(-1);
        var moved = 0;
        composer.CursorMoved += at => moved = at;
        composer.Mention();
        Assert.AreEqual("🙂 @Berta  tail", composer.Draft);
        Assert.AreEqual(10, moved);
        Assert.IsFalse(composer.HasSuggestions);
        composer.Send();
        CollectionAssert.Contains(core.Calls, $"text 🙂 @Berta  tail to {Ana}, reply -, preview True @Berta@lid");
    }

    [TestMethod]
    public void AClosedListStaysClosedForThatAt()
    {
        core.People = [Person("Ana")];
        composer.Draft = "@";
        composer.DismissSuggestions();
        composer.Draft = "@A";
        Assert.IsFalse(composer.HasSuggestions);
        composer.Draft = "@A @";
        Assert.IsTrue(composer.HasSuggestions);
        composer.Open("other");
        Assert.IsFalse(composer.HasSuggestions);
    }

    [TestMethod]
    public void AttachingFilesHidesTheLink()
    {
        core.Link = new DraftLink("xat.example", false, null);
        composer.Draft = "xat.example";
        composer.Attach(["/a.jpg"]);
        Assert.IsFalse(composer.HasLink);
        composer.Attachments.Clear();
        Assert.IsTrue(composer.HasLink);
    }
}
