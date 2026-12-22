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
