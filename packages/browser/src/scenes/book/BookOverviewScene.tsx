import { Dialog } from '@stump/components'
import { useEffect, useState } from 'react'
import { Helmet } from 'react-helmet'
import { useParams } from 'react-router'

import { useBookOverview } from '@/components/book'
import { BookHeader } from '@/components/book/BookHeader'
import { BookInfoSheet } from '@/components/book/BookInfoSheet'
import { BookOverviewDetails } from '@/components/book/BookOverviewDetails'
import { BookReadActions } from '@/components/book/BookReadActions'
import { SceneContainer } from '@/components/container'
import { ProminentThumbnailImage } from '@/components/thumbnail'
import { useTranslate } from '@/hooks/useTranslate'

import BooksAfterCursor from './BooksAfterCursor'

export default function BookOverviewScene() {
	const { id } = useParams()
	const {
		data: { mediaById: media },
	} = useBookOverview(id || '')

	if (!media) {
		throw new Error('Book not found')
	}

	const [isInfoSheetOpen, setIsInfoSheetOpen] = useState(false)
	// NoirPanther (B13): the cover opens full-height in a lightbox
	const [coverOpen, setCoverOpen] = useState(false)
	const { t } = useTranslate()

	useEffect(() => {
		const el =
			document.querySelector('[data-artificial-scroll="true"]') || document.getElementById('main')
		el?.scrollTo({ top: 0, behavior: 'smooth' })
	}, [id])

	return (
		<>
			<Helmet>
				<title>NoirPanther | {media.resolvedName}</title>
			</Helmet>

			<BookHeader fragment={media} onInfoClick={() => setIsInfoSheetOpen(true)} />

			<SceneContainer className="gap-8 @container">
				<div className="gap-6 @xl:grid-cols-[11rem_minmax(0,1fr)] @3xl:grid-cols-[13rem_minmax(0,1fr)] grid grid-cols-1">
					<div className="gap-3 @xl:max-w-none max-w-56 mx-auto flex w-full flex-col">
						{/* Click the cover → full-height lightbox (Esc / ✕ / click outside closes) */}
						<button
							type="button"
							className="w-full cursor-zoom-in rounded-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
							aria-label={t('scenes.book.BookOverviewScene.openCover')}
							onClick={() => setCoverOpen(true)}
						>
							<ProminentThumbnailImage
								src={media.thumbnail.url}
								alt={media.resolvedName}
								placeholderData={media.thumbnail.metadata}
							/>
						</button>
						<Dialog open={coverOpen} onOpenChange={setCoverOpen}>
							<Dialog.Content
								size="gargantuan"
								className="p-0 sm:min-h-0 flex w-auto max-w-[96vw] items-center justify-center border-0 bg-transparent shadow-none ring-0"
								aria-describedby={undefined}
							>
								<Dialog.Title className="sr-only">{media.resolvedName}</Dialog.Title>
								<img
									src={media.thumbnail.url}
									alt={media.resolvedName}
									className="shadow-2xl max-h-[92vh] max-w-[96vw] rounded-md object-contain"
								/>
								<Dialog.Close
									aria-label={t('scenes.book.BookOverviewScene.closeCover')}
									className="right-2 top-2 size-9 bg-black/60 text-white hover:bg-black/80 rounded-full"
								/>
							</Dialog.Content>
						</Dialog>
						<BookReadActions fragment={media} />
					</div>

					<BookOverviewDetails fragment={media} />
				</div>

				<BooksAfterCursor cursor={media.id} />
			</SceneContainer>

			<BookInfoSheet
				fragment={media}
				isOpen={isInfoSheetOpen}
				onClose={() => setIsInfoSheetOpen(false)}
			/>
		</>
	)
}
