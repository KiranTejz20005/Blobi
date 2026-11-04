import test from 'node:test';
import assert from 'node:assert/strict';
import { PRICING_TIERS, PRICING_CONFIG, FAQS, AUDIENCE_PERSONAS } from './content';

test('pricing configuration has Free Forever and ₹99 Early-Bird Pro with 25 member queue', () => {
  assert.equal(PRICING_CONFIG.freePrice, 0);
  assert.equal(PRICING_CONFIG.earlyBirdPrice, 99);
  assert.equal(PRICING_CONFIG.standardPrice, 399);
  assert.equal(PRICING_CONFIG.totalOfferSpots, 25);
  assert.equal(PRICING_CONFIG.currentQueueClaimed, 20);
  assert.equal(PRICING_CONFIG.spotsLeft, 5);
  
  const freeTier = PRICING_TIERS.find(t => t.id === 'free');
  assert.ok(freeTier);
  assert.equal(freeTier?.devices, 1);
  assert.equal(freeTier?.priceFormatted, 'Free Forever');

  const proTier = PRICING_TIERS.find(t => t.id === 'pro');
  assert.ok(proTier);
  assert.equal(proTier?.devices, 3);
  assert.equal(proTier?.priceFormatted, '₹99');
  assert.equal(proTier?.originalPriceFormatted, '₹399');
});

test('all 13 Blobi FAQs are properly loaded with accurate answers', () => {
  assert.equal(FAQS.length, 13);
  assert.ok(FAQS[0].question.includes('Blobi'));
  for (const faq of FAQS) {
    assert.ok(faq.question.length > 5, `Question too short: ${faq.question}`);
    assert.ok(faq.answer.length > 10, `Answer too short for question: ${faq.question}`);
  }
});

test('audience personas contains 6 distinct Blobi roles', () => {
  assert.equal(AUDIENCE_PERSONAS.length, 6);
  const titles = AUDIENCE_PERSONAS.map(p => p.title);
  assert.ok(titles.includes('Developers'));
  assert.ok(titles.includes('AI Power Users'));
  assert.ok(titles.includes('Students'));
  assert.ok(titles.includes('Creators'));
  assert.ok(titles.includes('Productivity Enthusiasts'));
  assert.ok(titles.includes('Multitaskers'));
});
